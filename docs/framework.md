# Advanced Features

This document covers the advanced features of the Toxi framework that go beyond basic routing and request handling.

## API Versioning

Toxi supports multiple approaches to API versioning to maintain backward compatibility while evolving your API.

### URL-based Versioning

```rust
use toxi::prelude::*;

async fn list_users_v1() -> Response { Response::text("v1 list") }
async fn create_user_v1() -> Response { Response::text("v1 create") }
async fn list_users_v2() -> Response { Response::text("v2 list") }
async fn create_user_v2() -> Response { Response::text("v2 create") }

let mut router = Router::new();

// Version 1 API
router.get("/api/v1/users", list_users_v1);
router.post("/api/v1/users", create_user_v1);

// Version 2 API
router.get("/api/v2/users", list_users_v2);
router.post("/api/v2/users", create_user_v2);
```

### Header-based Versioning

```rust
use toxi::prelude::*;

async fn handle_v1_api(_req: Request) -> Result<Response> { Ok(Response::text("v1")) }
async fn handle_v2_api(_req: Request) -> Result<Response> { Ok(Response::text("v2")) }

async fn versioned_handler(req: Request) -> Result<Response> {
    let version = req.headers()
        .get("accept")
        .and_then(|hv| hv.to_str().ok())
        .and_then(|s| {
            if s.contains("version=2") {
                Some(2)
            } else {
                Some(1) // Default version
            }
        })
        .unwrap_or(1);

    match version {
        1 => handle_v1_api(req).await,
        2 => handle_v2_api(req).await,
        _ => Err(Error::BadRequest("Unsupported API version".to_string())),
    }
}
```

`toxi::VersionedRouter` does this for you: one `Router` per
`toxi::ApiVersion`, picked per request.

### Query Parameter Versioning

A handler takes either the raw `Request` or extractors, so this one reads
the version with `Query` and hands off to plain functions.

```rust
use toxi::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct ApiVersionQuery {
    version: Option<u32>,
}

async fn handle_v1_api() -> Result<Response> { Ok(Response::text("v1")) }
async fn handle_v2_api() -> Result<Response> { Ok(Response::text("v2")) }

async fn query_versioned_handler(
    Query(params): Query<ApiVersionQuery>
) -> Result<Response> {
    let version = params.version.unwrap_or(1);

    match version {
        1 => handle_v1_api().await,
        2 => handle_v2_api().await,
        _ => Err(Error::BadRequest("Unsupported API version".to_string())),
    }
}
```

## Background Jobs

Toxi includes a background job system for processing tasks asynchronously.

### Job Definition

```rust
use toxi::queue::{Job, JobResult};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct EmailJob {
    recipient: String,
    subject: String,
    body: String,
}

#[async_trait::async_trait]
impl Job for EmailJob {
    async fn perform(&self) -> JobResult {
        // Send email logic here
        println!("Email sent to: {}", self.recipient);
        Ok(())
    }

    // a fixed name keeps queued jobs valid if the type is renamed
    fn name() -> &'static str {
        "email"
    }
}
```

`perform` returns `Err(QueueError::JobFailed(..))` to fail the job. It is
retried up to `max_retries()` runs in total (three by default) and then
moved to the dead letter queue.

### Queue Usage

```rust
use std::sync::Arc;
use std::time::Duration;
use toxi::queue::{job::JobWrapper, Job, JobResult, Queue, Worker};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct EmailJob {
    recipient: String,
    subject: String,
    body: String,
}

#[async_trait::async_trait]
impl Job for EmailJob {
    async fn perform(&self) -> JobResult {
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a queue
    let queue = Arc::new(Queue::memory()); // or Queue::new(Arc::new(RedisBackend::new(..)))

    // Create a job
    let email_job = EmailJob {
        recipient: "user@example.com".to_string(),
        subject: "Welcome!".to_string(),
        body: "Thank you for joining us.".to_string(),
    };

    // Enqueue the job
    queue.enqueue(JobWrapper::new(&email_job)?).await?;

    // Process jobs
    let handle = Worker::new(queue.clone())
        .register::<EmailJob>()
        .poll_interval(Duration::from_millis(20))
        .spawn();

    tokio::time::sleep(Duration::from_millis(100)).await;
    handle.shutdown().await;

    Ok(())
}
```

### Scheduled Jobs (Cron)

A job becomes recurring with `with_cron`. The expression has six fields
(second, minute, hour, day of month, month, day of week) and is read as
UTC. The worker books the next run each time the job completes.

```rust
use toxi::queue::{job::JobWrapper, Job, JobResult, Queue};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct DailyReportJob;

#[async_trait::async_trait]
impl Job for DailyReportJob {
    async fn perform(&self) -> JobResult {
        // Generate daily report
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let queue = Queue::memory();

    // Schedule a job to run daily at midnight
    let job = JobWrapper::new(&DailyReportJob)?.with_cron("0 0 0 * * *".to_string())?;
    queue.enqueue(job).await?;

    Ok(())
}
```

## Real-time Features

Toxi provides real-time communication capabilities through WebSockets and Server-Sent Events (SSE).

### WebSocket Support

The `WebSocketUpgrade` extractor does the handshake (the socket type
needs the `ws` feature). A `WebSocketManager` from `toxi::realtime`,
kept in state, fans messages out to every subscriber.

```rust
use std::sync::Arc;
use toxi::prelude::*;
use toxi::realtime::{Message as Broadcast, WebSocketManager};
use toxi::ws::Message;

async fn websocket_handler(
    ws: WebSocketUpgrade,
    State(ws_manager): State<Arc<WebSocketManager>>,
) -> Response {
    ws.on_upgrade_socket(move |mut socket, _extensions| async move {
        // Handle WebSocket messages
        while let Some(msg) = socket.recv().await {
            match msg {
                Ok(msg) if msg.is_close() => break,
                Ok(msg) => {
                    let Ok(text) = msg.to_text() else { continue };
                    let text = text.to_string();

                    // Echo the message back
                    if socket.send(Message::Text(format!("Echo: {text}"))).await.is_err() {
                        break;
                    }

                    // Broadcast to all connected clients
                    let _ = ws_manager.broadcast(Broadcast::text(text)).await;
                }
                Err(e) => {
                    println!("WebSocket error: {}", e);
                    break;
                }
            }
        }
    })
}

let mut router = Router::new();
router.with_state(Arc::new(WebSocketManager::new()));
router.get("/ws", websocket_handler);
```

### Server-Sent Events (SSE)

```rust
use toxi::prelude::*;

async fn sse_handler(_req: Request) -> Result<Response> {
    let events = futures::stream::iter(vec![
        Ok::<_, std::convert::Infallible>(format!("data: {}\n\n", "Connected")),
        Ok(format!("data: {}\n\n", "Message 1")),
        Ok(format!("data: {}\n\n", "Message 2")),
    ]);

    // sets text/event-stream and turns off caching and proxy buffering
    Ok(Response::event_stream(Body::from_stream(events)))
}
```

For a stream that keeps going, write into `Body::channel()` from a spawned
task. `toxi::realtime::SseEvent` formats one event in the wire format.

## Caching

Toxi provides in-memory and Redis caches behind one `Cache` trait.

### Cache Setup

```rust
use toxi::cache::{Cache, MemoryCache, RedisCache};

// In-memory cache (for development/simple use)
let memory_cache = MemoryCache::new();

// Redis cache (for production/distributed systems)
// let redis_cache = RedisCache::new("redis://127.0.0.1:6379")?;
```

### Cache Operations

```rust
use toxi::cache::{Cache, MemoryCache};

async fn cache_examples(cache: &impl Cache) -> Result<(), Box<dyn std::error::Error>> {
    // Store data in cache
    cache.set("user:123", &"John Doe", Some(std::time::Duration::from_secs(3600))).await?;

    // Retrieve data from cache
    if let Some(value) = cache.get::<String>("user:123").await? {
        println!("Cached value: {}", value);
    } else {
        println!("Value not in cache, fetching from database...");
        // Fetch from database and cache it
    }

    // Delete from cache
    cache.delete("user:123").await?;

    // Clear all cache
    cache.flush().await?;

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    cache_examples(&MemoryCache::new()).await
}
```

A TTL of `None` means the backend default, one hour, not "never expires".
On Redis, `flush` empties the whole Redis database.

## File Storage

Toxi provides file storage capabilities with support for local and cloud storage.

### Local Storage

```rust,no_run
use toxi::storage::{Storage, LocalStorage};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let local_storage = LocalStorage::new("./uploads")?;
    Ok(())
}
```

### S3 Storage

Behind the `storage-s3` feature. Credentials come from the usual AWS
environment variables and config files.

```rust,no_run
use toxi::storage::{Storage, S3Storage};
use toxi::storage::s3::S3Config;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = S3Config::new("bucket-name", "region")
        .with_public_url("https://cdn.example.com");
    let s3_storage = S3Storage::new(config).await?;
    Ok(())
}
```

### File Operations

```rust
use toxi::storage::{LocalStorage, Storage};

async fn file_operations(storage: &impl Storage) -> Result<(), Box<dyn std::error::Error>> {
    // Upload a file
    let remote_path = "uploads/file.txt";
    let stored = storage.put(remote_path, bytes::Bytes::from_static(b"hello")).await?;

    // Download a file
    let contents = storage.get(remote_path).await?;
    assert_eq!(&contents[..], b"hello");

    // Get file URL (for public access); None on local disk
    if let Some(file_url) = &stored.url {
        println!("File URL: {}", file_url);
    }

    // Delete a file
    storage.delete(remote_path).await?;

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::temp_dir().join("toxi-framework-doc");
    file_operations(&LocalStorage::new(&dir)?).await?;
    let _ = std::fs::remove_dir_all(dir);
    Ok(())
}
```

`exists`, `metadata` and `list(prefix)` round out the trait.

## Email Sending

Toxi provides email sending capabilities.

### Email Configuration

```rust
use toxi::mail::{Mailer, SmtpConfig, SmtpTransport};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let smtp_config = SmtpConfig::new("smtp.example.com", 587)
        .credentials("username", "password");
    let smtp_transport = SmtpTransport::from_config(smtp_config)?;

    let mailer = Mailer::new(smtp_transport);
    Ok(())
}
```

### Sending Emails

```rust,no_run
use toxi::mail::{Mailer, Message, SmtpTransport};

async fn send_emails(mailer: &Mailer<SmtpTransport>) -> Result<(), Box<dyn std::error::Error>> {
    let message = Message::new()
        .from("app@example.com")
        .to("recipient@example.com")
        .subject("Hello from Toxi!")
        .text("This is a test email from the Toxi framework.")
        .html("<h1>Hello!</h1><p>This is a <strong>HTML</strong> email.</p>");

    mailer.send(message).await?;

    Ok(())
}
```

## Security Features

### Rate Limiting

A sliding window limiter you call from a handler or your own middleware.

```rust
use toxi_middleware::{RateLimiter, RateLimitConfig};

#[tokio::main]
async fn main() {
    let rate_limiter = RateLimiter::new(RateLimitConfig {
        requests_per_minute: 100,
        requests_per_hour: Some(2000),
    });

    // true while the client is under its allowance
    let allowed = rate_limiter.check("203.0.113.7", "/api/login").await;
    assert!(allowed);
}
```

### CSRF Protection

```rust
use toxi_middleware::{CsrfLayer, CsrfConfig};

let csrf_layer = CsrfLayer::new(CsrfConfig {
    exempt_paths: vec!["/webhooks/".to_string()],
    ..CsrfConfig::default()
});
```

The token travels in a `csrf_token` cookie and has to come back in an
`x-csrf-token` header on `POST`, `PUT`, `PATCH` and `DELETE`.

### XSS Sanitization

```rust
use toxi::security::sanitize;

// Sanitize user input to prevent XSS
let user_input = "<script>alert('XSS')</script>";
let sanitized = sanitize::escape_html(user_input);
println!("Sanitized: {}", sanitized); // Safe output
assert!(!sanitized.contains('<'));
```

`sanitize_html` keeps a safe subset of tags instead, and `strip_tags`
removes them all.

## Configuration Management

Toxi provides flexible configuration management.

### Configuration Struct

`Config` has the built-in sections (`app`, `server`, `database`,
`cache`, `queue`, `security`). A table of your own in the same file is
read with `get`:

```rust,no_run
use toxi::config::Config;
use serde::Deserialize;

// [auth] in the toml file
#[derive(Deserialize, Clone)]
struct AuthConfig {
    jwt_secret: String,
    session_timeout: u64,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load configuration
    let config = Config::load_from("config/app.toml")?;

    println!("{}:{}", config.server.host, config.server.port);
    println!("{} ({} connections)", config.database.url, config.database.pool_size);

    let auth: AuthConfig = config.get_required("auth")?;
    println!("sessions last {}s", auth.session_timeout);
    Ok(())
}
```

`Config::load()` reads `toxi.toml` from the working directory instead.

### Environment-based Configuration

```rust
use std::env;

// Load from environment variables
let db_url = env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite::memory:".to_string());
let port: u16 = env::var("PORT")
    .unwrap_or_else(|_| "3000".to_string())
    .parse()
    .unwrap_or(3000);
```

`Config::load()` already applies `DATABASE_URL`, `PORT`, `SERVER_HOST`
and friends on top of the file, so reading them by hand is only needed
outside it.

## Testing Utilities

Toxi provides testing utilities to make testing easier.

### Test Server

No port is opened: the request goes straight through the router.

```rust
use toxi::prelude::*;
use toxi_testing::{test_router, TestRequest, TestResponse};

async fn ok() -> Response { Response::text("OK") }

#[tokio::main]
async fn main() -> Result<()> {
    // Create a test server with your router
    let mut router = Router::new();
    router.get("/test", ok);
    let mut server = test_router(router);

    // Make requests to the test server
    let raw = server.call(TestRequest::get("/test").build_toxi()).await?;
    let response = TestResponse::from_toxi_response(raw).await;

    // Assert response
    assert_eq!(response.status(), 200);
    assert_eq!(response.text().unwrap(), "OK");

    Ok(())
}
```

A handler error, or a path with no route, comes back as `Err` from
`call`, so you can match on the `toxi::Error` variant.

### Request Testing

```rust
use toxi::prelude::*;
use toxi_testing::{test_router, TestRequest};

async fn echo(Json(body): Json<Value>) -> Response { Response::json(body) }

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.post("/", echo);
    let mut server = test_router(router);

    // Build test requests
    let request = TestRequest::post("/")
        .header("authorization", "Bearer token")
        .json(&json!({"key": "value"}))
        .build_toxi();

    let response = server.call(request).await?;
    assert_eq!(response.status(), StatusCode::OK);
    Ok(())
}
```

`TestServer::new(service)` wraps any service, a whole middleware stack
included.

## Complete Advanced Example

Here's a complete example demonstrating several advanced features:

```rust,no_run
use toxi::prelude::*;
use toxi::auth::{JwtManager, Claims};
use toxi::template::{TemplateEngine, Context};
use sqlx::FromRow;
use std::sync::Arc;

#[derive(Model, FromRow, Serialize, Deserialize, Clone)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone)]
struct AppState {
    db: DbPool,
    jwt_manager: Arc<JwtManager>,
    template_engine: Arc<TemplateEngine>,
}

#[derive(Deserialize)]
struct CreateUser {
    name: String,
    email: String,
}

async fn create_user(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateUser>
) -> Result<Response> {
    let mut user = User {
        id: 0,
        name: payload.name,
        email: payload.email,
        created_at: chrono::Utc::now().timestamp(),
        updated_at: chrono::Utc::now().timestamp(),
    };

    user.create(&state.db).await.map_err(Error::internal)?;

    // Create JWT for the new user
    let claims = Claims::new(user.id.to_string(), 7 * 24 * 3600);

    let token = state.jwt_manager.generate_token(&claims)
        .map_err(|e| Error::InternalServerError(e.to_string()))?;

    Ok(Response::json(json!({
        "user": user,
        "token": token
    })))
}

async fn analytics(
    State(state): State<Arc<AppState>>
) -> Result<Response> {
    let users = User::all(&state.db).await.map_err(Error::internal)?;

    let mut context = Context::new();
    context.set("user_count", users.len());
    context.set("users", users);
    context.set("title", "Analytics Dashboard");

    let html = state.template_engine.render("analytics", &context)
        .map_err(|e| Error::InternalServerError(e.to_string()))?;

    Ok(Response::html(html))
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize components
    let db = DbPool::connect("sqlite::memory:").await.map_err(Error::internal)?;

    // Initialize JWT manager
    let jwt_manager = JwtManager::new("your-secret-key-change-in-production".to_string());

    // Initialize template engine
    let mut template_engine = TemplateEngine::new();
    template_engine.add_template("analytics", r#"
    <!DOCTYPE html>
    <html>
    <head><title>{{ title }}</title></head>
    <body>
        <h1>{{ title }}</h1>
        <div>Total Users: {{ user_count }}</div>
        <ul>
        {% for user in users %}
            <li>{{ user.name }} - {{ user.email }}</li>
        {% endfor %}
        </ul>
    </body>
    </html>
    "#).map_err(|e| Error::InternalServerError(e.to_string()))?;
    // Note: for production apps, prefer TemplateContext::new("templates") in state

    let app_state = Arc::new(AppState {
        db,
        jwt_manager: Arc::new(jwt_manager),
        template_engine: Arc::new(template_engine),
    });

    // Setup routes
    let mut router = Router::new();
    router.post("/api/users", create_user);
    router.get("/analytics", analytics);

    // Inject state into router
    router.with_state(app_state);

    // Apply middleware
    let service = ServiceBuilder::new()
        .layer(LoggerLayer)
        .service(router);

    println!("Advanced Toxi app running on http://127.0.0.1:3000");
    println!("Features: Database ORM, JWT Authentication, Templates, Middleware");
    println!("API: POST /api/users");
    println!("Analytics: GET /analytics");

    Server::new(service)
        .with_cors(CorsConfig::permissive())
        .listen("127.0.0.1:3000")
        .await
}
```

## Performance Optimization Tips

1. **Connection Pooling**: Always use database connection pools in production
2. **Caching**: Implement strategic caching for expensive operations
3. **Compression**: Enable response compression for larger payloads
4. **Async Operations**: Keep I/O operations asynchronous to maintain throughput
5. **Resource Cleanup**: Properly clean up resources to prevent memory leaks
6. **Monitoring**: Implement metrics and logging for performance monitoring
7. **Database Indexing**: Properly index database tables for optimal queries
8. **Batch Operations**: Use batch operations when processing multiple items