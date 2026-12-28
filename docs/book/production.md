# Production Setup

Deploying Toxi applications to production requires careful consideration of performance, security, monitoring, and reliability. This chapter covers everything you need to know to run Toxi applications in production.

## Overview

Production setup includes:
- Environment configuration
- Security hardening
- Performance optimization
- Monitoring and logging
- Deployment strategies
- Scaling considerations
- Backup and disaster recovery

## Environment Configuration

Toxi uses `toxi.toml` as the primary configuration source, with optional `.env` support.

### toxi.toml for production

```toml
# toxi.toml
[server]
host = "0.0.0.0"
port = 80

[database]
url = "${DATABASE_URL}"

[env]
# These are injected into the process environment at startup.
# In production, you typically set these via the deployment platform
# (Docker env, Kubernetes secrets, etc.) rather than committing them.
APP_NAME = "myapp"
```

### Using environment variables

Reference OS env vars in your config using the `${VAR}` syntax, or set them directly in the `[env]` table:

```bash
# Production environment variables (set via your deployment platform)
export DATABASE_URL="postgresql://user:pass@prod-db:5432/app_prod"
export REDIS_URL="redis://prod-redis:6379"
export JWT_SECRET="long-random-string-here"
```

```toml
# toxi.toml
[database]
url = "postgres://localhost/app_dev"  # development default

[env]
JWT_SECRET = "dev-secret-change-in-prod"
```

In production, the OS `DATABASE_URL` and `JWT_SECRET` will override the `toxi.toml` defaults.

### Configuration Loading

Load configuration with `Config::load()`:

```rust,no_run
use toxi::prelude::*;
use toxi_config::Config;
# async fn create_routes(_router: &mut Router) -> Result<()> { Ok(()) }

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::load()
        .map_err(|e| Error::InternalServerError(format!("Config error: {}", e)))?;

    println!("Running on {}:{}, env={}",
        config.server.host,
        config.server.port,
        config.environment().as_str(),
    );

    // DATABASE_URL from the environment has already been folded into config.database.url
    let _db_url = config.database.url.clone();

    // Initialize database, cache, etc.
    let mut app = Application::new(config);
    create_routes(app.router_mut()).await?;

    app.run().await
    // or: build a Router and call Server::new(router).listen(addr)
}
```

### Skipping .env in production

In production deployments, set `TOXI_SKIP_DOTENV=1` so that config comes entirely from OS environment variables and `toxi.toml`:

```bash
TOXI_SKIP_DOTENV=1 ./target/release/myapp
```

## Security Hardening

Security headers come from `SecurityHeadersLayer`, the body size limit from the server, and rate limiting from `RateLimiter` wrapped in a small middleware. Router middleware is a `tower::Layer` whose service implements `Endpoint`; layers that wrap the whole router go in a `ServiceBuilder`:

```rust
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use toxi::prelude::*;
use toxi::middleware::{
    FrameOptions, RateLimitConfig, RateLimiter, SecurityHeadersConfig, SecurityHeadersLayer,
};
use toxi::router::Endpoint;
# async fn index() -> Result<Response> { Ok(Response::text("ok")) }

// Security headers on every response
let security_headers = SecurityHeadersLayer::new(SecurityHeadersConfig {
    // Content Security Policy
    csp: Some(
        "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; \
         img-src 'self' data: https:; font-src 'self' https:; connect-src 'self' https://*.sentry.io"
            .to_string(),
    ),
    // Strict-Transport-Security: max-age=31536000; includeSubDomains
    hsts_max_age: Some(31_536_000),
    frame_options: FrameOptions::SameOrigin,
    content_type_options: true, // X-Content-Type-Options: nosniff
    xss_protection: true,       // X-XSS-Protection: 1; mode=block
    referrer_policy: Some("strict-origin-when-cross-origin".to_string()),
});

// Rate limiting middleware, keyed on the client address
type BoxFut = Pin<Box<dyn Future<Output = Result<Response>> + Send>>;

struct RateLimit<S> {
    inner: S,
    limiter: Arc<RateLimiter>,
}

impl<S: Endpoint> Endpoint for RateLimit<S> {
    fn call(&self, req: Request) -> BoxFut {
        // behind a proxy you trust, take the client from x-forwarded-for
        let client_ip = req.headers()
            .get("x-forwarded-for")
            .and_then(|hv| hv.to_str().ok())
            .unwrap_or("unknown")
            .to_string();

        let limiter = self.limiter.clone();
        let next = self.inner.call(req);
        Box::pin(async move {
            if !limiter.check(&client_ip, "api").await {
                return Err(Error::RateLimited("Too many requests".to_string()));
            }
            next.await
        })
    }
}

struct RateLimitLayer(Arc<RateLimiter>);

impl<S> tower::Layer<S> for RateLimitLayer {
    type Service = RateLimit<S>;
    fn layer(&self, inner: S) -> Self::Service {
        RateLimit { inner, limiter: self.0.clone() }
    }
}

let limiter = Arc::new(RateLimiter::new(RateLimitConfig {
    requests_per_minute: 100,
    requests_per_hour: Some(2_000),
}));

let mut router = Router::new().layer(RateLimitLayer(limiter));
router.get("/", index);

let service = ServiceBuilder::new()
    .layer(security_headers)
    .service(router);

// Bodies over the limit get 413 before your handler runs (10 MB is also the default)
let server = Server::new(service).with_body_limit(10 * 1024 * 1024);
# let _ = server;
```

## Performance Optimization

Size the database pool, cache responses, compress them, and let static assets be cached by the browser:

```rust
use std::time::Duration;
use toxi::prelude::*;
use toxi::db::PoolOptions;
use toxi::middleware::CompressLayer;
use toxi_template::static_files::{handler_for, StaticFiles};
# async fn index() -> Result<Response> { Ok(Response::text("ok")) }

// Connection pooling
async fn connect_db(url: &str) -> DbResult<DbPool> {
    let options = PoolOptions {
        min_connections: 5,
        max_connections: 20, // total for this pool
        connect_timeout: Duration::from_secs(30),
        idle_timeout: Some(Duration::from_secs(600)),
        ..PoolOptions::default()
    }
    .with_retries(3, Duration::from_secs(1));

    DbPool::connect_with_options(url, options).await
}

// Static files with long-lived caching, for hashed asset names.
// StaticFiles also sets ETag and Last-Modified and answers 304s and ranges.
let mut router = Router::new();
router.get(
    "/assets/*path",
    handler_for(
        StaticFiles::new("public/assets", Some("/assets".to_string()))
            .with_cache_control("public, max-age=31536000, immutable"),
    ),
);
router.get("/", index);

// Response cache for GET requests, then compression
let cache = CacheLayer::builder()
    .default_ttl(Duration::from_secs(60))
    .cache_get(true)
    .build();

let service = ServiceBuilder::new()
    .layer(cache)
    .layer(CompressLayer::new()) // gzip or deflate, bodies from 1 KiB
    .service(router);

let server = Server::new(service);
# let _ = (server, connect_db);
```

## Monitoring and Logging

`LoggerLayer` writes one log line per request and `MetricsLayer` records counts and durations that `toxi::utils::render_prometheus()` renders for Prometheus. If you want structured JSON logs or your own counters, write a layer:

```rust
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use toxi::prelude::*;
use toxi::router::Endpoint;

type BoxFut = Pin<Box<dyn Future<Output = Result<Response>> + Send>>;

// Structured logging middleware: one JSON line per request, errors included
struct JsonLog<S>(S);

impl<S: Endpoint> Endpoint for JsonLog<S> {
    fn call(&self, req: Request) -> BoxFut {
        let start = std::time::Instant::now();
        let method = req.method().to_string();
        let uri = req.uri().to_string();
        let user_agent = req.headers()
            .get("user-agent")
            .and_then(|hv| hv.to_str().ok())
            .unwrap_or("unknown")
            .to_string();
        let remote_addr = req.headers()
            .get("x-forwarded-for")
            .and_then(|hv| hv.to_str().ok())
            .unwrap_or("unknown")
            .to_string();

        let next = self.0.call(req);
        Box::pin(async move {
            let response = next.await;
            let duration = start.elapsed();

            let status = match &response {
                Ok(r) => r.status().as_u16(),
                Err(e) => e.status_code().as_u16(),
            };
            let mut log_entry = json!({
                "timestamp": chrono::Utc::now().to_rfc3339(),
                "level": "info",
                "event": "http_request",
                "method": method,
                "uri": uri,
                "user_agent": user_agent,
                "remote_addr": remote_addr,
                "status": status,
                "duration_ms": duration.as_millis() as u64,
                "service": "toxi-app"
            });

            if let Err(error) = &response {
                log_entry["level"] = json!("error");
                log_entry["error"] = json!(error.to_string());
                log_entry["error_type"] = json!(error_type_name(error));
            }

            // JSON to stdout
            println!("{}", log_entry);

            response
        })
    }
}

struct JsonLogLayer;

impl<S> tower::Layer<S> for JsonLogLayer {
    type Service = JsonLog<S>;
    fn layer(&self, inner: S) -> Self::Service {
        JsonLog(inner)
    }
}

fn error_type_name(error: &Error) -> &'static str {
    match error {
        Error::NotFound(_) => "NotFound",
        Error::BadRequest(_) => "BadRequest",
        Error::Unauthorized(_) => "Unauthorized",
        Error::Forbidden(_) => "Forbidden",
        Error::RateLimited(_) => "RateLimited",
        Error::Validation(_) => "Validation",
        Error::InternalServerError(_) => "InternalServerError",
        Error::ServiceUnavailable(_) => "ServiceUnavailable",
        _ => "Other",
    }
}

// Metrics collection
pub struct RequestMetrics {
    pub total_requests: AtomicU64,
    pub total_errors: AtomicU64,
    pub total_2xx: AtomicU64,
    pub total_3xx: AtomicU64,
    pub total_4xx: AtomicU64,
    pub total_5xx: AtomicU64,
}

impl RequestMetrics {
    pub fn new() -> Self {
        Self {
            total_requests: AtomicU64::new(0),
            total_errors: AtomicU64::new(0),
            total_2xx: AtomicU64::new(0),
            total_3xx: AtomicU64::new(0),
            total_4xx: AtomicU64::new(0),
            total_5xx: AtomicU64::new(0),
        }
    }

    pub fn increment_request(&self, status_code: u16) {
        self.total_requests.fetch_add(1, Ordering::SeqCst);

        match status_code {
            200..=299 => {
                self.total_2xx.fetch_add(1, Ordering::SeqCst);
            }
            300..=399 => {
                self.total_3xx.fetch_add(1, Ordering::SeqCst);
            }
            400..=499 => {
                self.total_4xx.fetch_add(1, Ordering::SeqCst);
            }
            500..=599 => {
                self.total_5xx.fetch_add(1, Ordering::SeqCst);
                self.total_errors.fetch_add(1, Ordering::SeqCst);
            }
            _ => {}
        }
    }

    pub fn get_stats(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            total_requests: self.total_requests.load(Ordering::SeqCst),
            total_errors: self.total_errors.load(Ordering::SeqCst),
            total_2xx: self.total_2xx.load(Ordering::SeqCst),
            total_3xx: self.total_3xx.load(Ordering::SeqCst),
            total_4xx: self.total_4xx.load(Ordering::SeqCst),
            total_5xx: self.total_5xx.load(Ordering::SeqCst),
        }
    }
}

pub struct MetricsSnapshot {
    pub total_requests: u64,
    pub total_errors: u64,
    pub total_2xx: u64,
    pub total_3xx: u64,
    pub total_4xx: u64,
    pub total_5xx: u64,
}

// Metrics endpoint
async fn metrics_endpoint(State(metrics): State<Arc<RequestMetrics>>) -> Result<Response> {
    let stats = metrics.get_stats();

    let metrics_json = json!({
        "uptime": get_uptime(),
        "requests": {
            "total": stats.total_requests,
            "2xx": stats.total_2xx,
            "3xx": stats.total_3xx,
            "4xx": stats.total_4xx,
            "5xx": stats.total_5xx,
        },
        "errors": {
            "total": stats.total_errors,
            "rate": if stats.total_requests > 0 {
                (stats.total_errors as f64 / stats.total_requests as f64) * 100.0
            } else {
                0.0
            }
        },
        "health": "healthy"
    });

    Ok(Response::json(metrics_json))
}

fn get_uptime() -> String {
    // track this from application start
    "0h 0m 0s".to_string()
}

let mut router = Router::new().layer(JsonLogLayer);
router.with_state(Arc::new(RequestMetrics::new()));
router.get("/metrics", metrics_endpoint);
```

## Deployment Strategies

Deploy your application with various strategies:

```bash
# Dockerfile for production deployment
FROM rust:1.92-bookworm AS builder

WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
# curl is for the compose healthcheck below
RUN apt-get update && apt-get install -y ca-certificates curl && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/my_app /usr/local/bin/my_app
EXPOSE 80
CMD ["my_app"]

# docker-compose.yml for production
version: '3.8'
services:
  app:
    build: .
    ports:
      - "80:80"
    environment:
      - TOXI_ENV=production
      - DATABASE_URL=postgresql://user:pass@db:5432/app_prod
      - REDIS_URL=redis://redis:6379
    depends_on:
      - db
      - redis
    restart: unless-stopped
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost/health"]
      interval: 30s
      timeout: 10s
      retries: 3
      start_period: 40s

  db:
    image: postgres:15
    environment:
      POSTGRES_DB: app_prod
      POSTGRES_USER: user
      POSTGRES_PASSWORD: pass
    volumes:
      - postgres_data:/var/lib/postgresql/data
    restart: unless-stopped

  redis:
    image: redis:7-alpine
    restart: unless-stopped

volumes:
  postgres_data:

# Kubernetes deployment example
apiVersion: apps/v1
kind: Deployment
metadata:
  name: toxi-app
spec:
  replicas: 3
  selector:
    matchLabels:
      app: toxi-app
  template:
    metadata:
      labels:
        app: toxi-app
    spec:
      containers:
      - name: app
        image: my-org/toxi-app:latest
        ports:
        - containerPort: 80
        env:
        - name: TOXI_ENV
          value: "production"
        - name: DATABASE_URL
          valueFrom:
            secretKeyRef:
              name: db-secret
              key: url
        resources:
          requests:
            memory: "256Mi"
            cpu: "250m"
          limits:
            memory: "512Mi"
            cpu: "500m"
        livenessProbe:
          httpGet:
            path: /health
            port: 80
          initialDelaySeconds: 30
          periodSeconds: 10
        readinessProbe:
          httpGet:
            path: /health
            port: 80
          initialDelaySeconds: 5
          periodSeconds: 5
---
apiVersion: v1
kind: Service
metadata:
  name: toxi-app-service
spec:
  selector:
    app: toxi-app
  ports:
    - protocol: TCP
      port: 80
      targetPort: 80
  type: LoadBalancer
```

## Health Checks

Implement health check endpoints:

```rust
use toxi::prelude::*;

// Health check endpoint
async fn health_check(_req: Request) -> Result<Response> {
    // Perform health checks
    let db_healthy = check_database_health().await;
    let cache_healthy = check_cache_health().await;
    let disk_space_ok = check_disk_space().await;

    let healthy = db_healthy && cache_healthy && disk_space_ok;

    let status = if healthy { "healthy" } else { "unhealthy" };

    let health_response = json!({
        "status": status,
        "checks": {
            "database": db_healthy,
            "cache": cache_healthy,
            "disk_space": disk_space_ok
        },
        "timestamp": chrono::Utc::now().to_rfc3339()
    });

    if healthy {
        Ok(Response::json(health_response))
    } else {
        Ok(Response::json(health_response)) // Still return 200 but with unhealthy status
    }
}

async fn readiness_check(_req: Request) -> Result<Response> {
    // Readiness check - is the app ready to serve traffic?
    let ready = check_readiness_conditions().await;

    if ready {
        Ok(Response::ok())
    } else {
        Err(Error::ServiceUnavailable("Application not ready".to_string()))
    }
}

async fn liveness_check(_req: Request) -> Result<Response> {
    // Liveness check - is the app alive?
    // Usually just a simple response to indicate the process is running
    Ok(Response::ok())
}

async fn check_database_health() -> bool {
    // Check database connectivity
    // In a real app, this would make a simple query
    true
}

async fn check_cache_health() -> bool {
    // Check cache connectivity
    // In a real app, this would ping the cache
    true
}

async fn check_disk_space() -> bool {
    // Check available disk space
    // In a real app, this would check actual disk usage
    true
}

async fn check_readiness_conditions() -> bool {
    // Check if all prerequisites are met
    check_database_health().await && check_cache_health().await
}
```

## Backup and Recovery

Implement backup strategies:

```rust
use toxi::prelude::*;
use toxi::json_response;
use tokio::fs;

// Backup handler
async fn backup_handler(_req: Request) -> Result<Response> {
    // Trigger a backup
    let backup_result = create_backup().await;

    match backup_result {
        Ok(backup_info) => Ok(json_response!({
            "status": "success",
            "backup": backup_info
        })),
        Err(e) => Err(Error::InternalServerError(format!("Backup failed: {}", e))),
    }
}

async fn create_backup() -> Result<BackupInfo> {
    // Create a database backup
    let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let backup_filename = format!("backup_{}.sql", timestamp);
    let backup_path = format!("./backups/{}", backup_filename);

    // Ensure backup directory exists
    fs::create_dir_all("./backups").await?;

    // In a real app, this would export the database
    // For example: pg_dump for PostgreSQL
    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await; // Simulate backup process

    // Create a dummy backup file for the example
    fs::write(&backup_path, "/* Database backup content */").await?;

    Ok(BackupInfo {
        filename: backup_filename,
        path: backup_path,
        size: 1024, // Size in bytes
        created_at: chrono::Utc::now().to_rfc3339(),
    })
}

#[derive(serde::Serialize)]
struct BackupInfo {
    filename: String,
    path: String,
    size: u64,
    created_at: String,
}

// Restore handler
async fn restore_handler(Path(backup_file): Path<String>) -> Result<Response> {
    // only plain file names from ./backups
    if backup_file.contains("..") || backup_file.contains('/') || backup_file.contains('\\') {
        return Err(Error::BadRequest("Invalid backup name".to_string()));
    }
    let backup_path = format!("./backups/{}", backup_file);

    if !std::path::Path::new(&backup_path).exists() {
        return Err(Error::NotFound(format!("No backup named {}", backup_file)));
    }

    // In a real app, this would restore the database from the backup
    let restore_result = restore_from_backup(&backup_path).await;

    match restore_result {
        Ok(_) => Ok(json_response!({
            "status": "success",
            "message": "Restore completed successfully"
        })),
        Err(e) => Err(Error::InternalServerError(format!("Restore failed: {}", e))),
    }
}

async fn restore_from_backup(_backup_path: &str) -> Result<()> {
    // In a real app, this would restore the database
    // For example: psql to import a PostgreSQL dump
    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await; // Simulate restore process
    Ok(())
}

// List backups
async fn list_backups(_req: Request) -> Result<Response> {
    let mut backups = Vec::new();

    // Scan backup directory
    let mut entries = fs::read_dir("./backups").await?;

    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("sql") {
            if let Some(filename) = path.file_name().and_then(|name| name.to_str()) {
                let metadata = entry.metadata().await?;
                backups.push(json!({
                    "filename": filename,
                    "size": metadata.len(),
                    "created_at": format!("{:?}", metadata.created())
                }));
            }
        }
    }

    // Sort by creation time (newest first)
    backups.sort_by(|a, b| {
        b["created_at"].as_str().cmp(&a["created_at"].as_str())
    });

    Ok(json_response!({
        "backups": backups,
        "count": backups.len()
    }))
}
```

## Scaling Considerations

Design for horizontal scaling:

```rust
use std::sync::Arc;
use toxi::prelude::*;
use toxi::json_response;

// Horizontal scaling considerations
pub struct ScalableAppState {
    pub app_id: String,
    pub instance_id: String,
    pub cluster_nodes: Vec<String>,
    pub shared_cache: Arc<dyn CacheProvider>,
    pub shared_database: Arc<dyn DatabaseProvider>,
    pub lock: Arc<dyn DistributedLock>,
}

// Cache provider trait for pluggable cache backends
pub trait CacheProvider: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: String, value: String, ttl: std::time::Duration) -> Result<()>;
    fn delete(&self, key: &str) -> Result<()>;
    fn clear(&self) -> Result<()>;
}

// Database provider trait for pluggable database backends
pub trait DatabaseProvider: Send + Sync {
    fn query(&self, sql: &str) -> Result<Vec<serde_json::Value>>;
    fn execute(&self, sql: &str) -> Result<u64>;
    // generic, so kept off the dyn vtable
    fn transaction<F, R>(&self, f: F) -> Result<R>
    where
        F: FnOnce(&dyn Transaction) -> Result<R>,
        Self: Sized;
}

pub trait Transaction {
    fn query(&self, sql: &str) -> Result<Vec<serde_json::Value>>;
    fn execute(&self, sql: &str) -> Result<u64>;
}

// Distributed lock for coordination between instances
pub trait DistributedLock: Send + Sync {
    fn acquire(&self, key: &str, ttl: std::time::Duration) -> Result<LockGuard>;
}

pub struct LockGuard;

impl Drop for LockGuard {
    fn drop(&mut self) {
        // Release lock automatically
    }
}

// Example of scaling-aware handler
async fn distributed_handler(
    State(app_state): State<Arc<ScalableAppState>>
) -> Result<Response> {
    // Use distributed locks for critical sections
    let lock = app_state.lock.acquire("critical_section", std::time::Duration::from_secs(30))?;

    // Perform critical operation
    let result = perform_critical_operation().await?;

    // Lock is automatically released when guard goes out of scope
    drop(lock);

    Ok(Response::json(result))
}

async fn perform_critical_operation() -> Result<serde_json::Value> {
    // Critical operation that should only run on one instance at a time
    Ok(json!({ "status": "completed" }))
}

// Load balancing considerations
async fn load_balancer_health_check(_req: Request) -> Result<Response> {
    // Return light-weight health check for load balancers
    Ok(Response::text("OK"))
}

// Instance-specific information
async fn instance_info(
    State(app_state): State<Arc<ScalableAppState>>
) -> Result<Response> {
    Ok(json_response!({
        "instance_id": app_state.instance_id,
        "app_id": app_state.app_id,
        "cluster_size": app_state.cluster_nodes.len(),
        "timestamp": chrono::Utc::now().to_rfc3339()
    }))
}
```

## Summary

Production setup for Toxi applications requires attention to:

- **Environment Configuration**: Proper configuration loading and environment variables
- **Security Hardening**: Headers, validation, rate limiting, and input sanitization
- **Performance Optimization**: Caching, compression, and connection pooling
- **Monitoring**: Logging, metrics, and health checks
- **Deployment**: Containerization, orchestration, and scaling
- **Backup and Recovery**: Regular backups and restore procedures
- **Scaling**: Horizontal scaling with shared resources

Following these practices ensures your Toxi applications are secure, performant, and reliable in production environments.