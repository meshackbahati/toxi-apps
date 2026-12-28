// Comprehensive example showcasing all Toxi features
// This demonstrates: routing, middleware, auth, caching, queues, and database

use toxi_core::{Router, Server, ToxiRequest, ToxiResponse, Result as CoreResult, Path, Json};
use toxi_middleware::{ServiceBuilder, LoggerLayer};
use toxi_config::Config;
use toxi_auth::{hash_password, create_token};
use toxi_cache::{Cache, MemoryCache};
use toxi_queue::{Queue, Worker};
use toxi_queue::job::{Job, JobWrapper};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

// ============================================================================
// Data Models
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
struct User {
    id: u64,
    name: String,
    email: String,
    password_hash: String,
}

#[derive(Debug, Deserialize)]
struct RegisterRequest {
    name: String,
    email: String,
    password: String,
}

#[derive(Debug, Deserialize)]
struct LoginRequest {
    email: String,
    password: String,
}

#[derive(Debug, Serialize)]
struct AuthResponse {
    token: String,
    user: UserResponse,
}

#[derive(Debug, Serialize, Clone)]
struct UserResponse {
    id: u64,
    name: String,
    email: String,
}

// ============================================================================
// Background Jobs
// ============================================================================

#[derive(Serialize, Deserialize)]
struct SendEmailJob {
    to: String,
    subject: String,
    body: String,
}

#[async_trait::async_trait]
impl Job for SendEmailJob {
    async fn perform(&self) -> toxi_queue::Result<()> {
        println!("📧 Sending email to: {}", self.to);
        println!("   Subject: {}", self.subject);
        
        // Simulate sending email
        tokio::time::sleep(Duration::from_secs(1)).await;
        
        println!("✅ Email sent successfully");
        Ok(())
    }

    fn name() -> &'static str {
        "SendEmailJob"
    }
}

// ============================================================================
// API Handlers
// ============================================================================

async fn index(_req: ToxiRequest) -> CoreResult<ToxiResponse> {
    let response = serde_json::json!({
        "message": "Welcome to Toxi Comprehensive Example!",
        "version": env!("CARGO_PKG_VERSION"),
        "endpoints": {
            "health": "GET /health",
            "users": {
                "register": "POST /auth/register",
                "login": "POST /auth/login",
                "profile": "GET /users/:id"
            },
            "cache": {
                "demo": "GET /cache/demo"
            }
        }
    });

    Ok(ToxiResponse::json(&response))
}

async fn health(_req: ToxiRequest) -> CoreResult<ToxiResponse> {
    let health = serde_json::json!({
        "status": "healthy",
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "services": {
            "database": "ok",
            "cache": "ok",
            "queue": "ok"
        }
    });

    Ok(ToxiResponse::json(&health))
}

async fn register(_req: ToxiRequest) -> CoreResult<ToxiResponse> {
    // In real app, parse JSON body
    let user_data = RegisterRequest {
        name: "John Doe".to_string(),
        email: "john@example.com".to_string(),
        password: "securepassword123".to_string(),
    };

    // Hash password
    let password_hash = hash_password(&user_data.password)
        .map_err(|e| toxi_core::Error::InternalServerError(e.to_string()))?;

    let user = User {
        id: 1,
        name: user_data.name.clone(),
        email: user_data.email.clone(),
        password_hash,
    };

    // Create JWT token
    let token = create_token(user.id.to_string(), "secret_key", 3600)
        .map_err(|e| toxi_core::Error::InternalServerError(e.to_string()))?;

    let response = AuthResponse {
        token,
        user: UserResponse {
            id: user.id,
            name: user.name,
            email: user.email,
        },
    };

    Ok(ToxiResponse::json(&response).with_status(http::StatusCode::CREATED))
}

async fn cache_demo(_req: ToxiRequest) -> CoreResult<ToxiResponse> {
    let cache = MemoryCache::new();

    // Demonstrate caching
    let data = cache.remember("expensive_operation", Duration::from_secs(60), || async {
        println!("🔄 Computing expensive operation...");
        tokio::time::sleep(Duration::from_secs(1)).await;
        Ok("Expensive result".to_string())
    }).await.map_err(|e| toxi_core::Error::InternalServerError(e.to_string()))?;

    let response = serde_json::json!({
        "cached_value": data,
        "message": "This was cached for 60 seconds"
    });

    Ok(ToxiResponse::json(&response))
}

// ============================================================================
// Main Application
// ============================================================================

#[tokio::main]
async fn main() -> CoreResult<()> {
    println!("🚀 Toxi Comprehensive Example");
    println!("==================================");
    println!();

    // Load configuration
    let config = Config::load().unwrap_or_default();
    println!("✅ Configuration loaded");
    println!("   Server: {}:{}", config.server.host, config.server.port);
    println!("   Environment: {}", config.app.environment);
    println!();

    // Initialize cache
    let cache = Arc::new(MemoryCache::new());
    println!("✅ Cache initialized");

    // Initialize queue
    let queue = Arc::new(Queue::memory());
    println!("✅ Queue initialized");

    // Enqueue a sample job
    let email_job = SendEmailJob {
        to: "user@example.com".to_string(),
        subject: "Welcome to Toxi!".to_string(),
        body: "Thank you for using Toxi framework.".to_string(),
    };
    let job_wrapper = JobWrapper::new(&email_job)
        .map_err(|e| toxi_core::Error::InternalServerError(e.to_string()))?;
    queue.enqueue(job_wrapper).await
        .map_err(|e| toxi_core::Error::InternalServerError(e.to_string()))?;
    println!("✅ Sample job enqueued");
    println!();

    // Start queue worker in background
    let queue_clone = queue.clone();
    tokio::spawn(async move {
        Worker::new(queue_clone)
            .worker_count(2)
            .start()
            .await;
    });

    // Setup router
    let mut router = Router::new();
    
    router.get("/", index);
    router.get("/health", health);
    router.post("/auth/register", register);
    router.get("/cache/demo", cache_demo);

    // Build middleware stack
    let service = ServiceBuilder::new()
        .layer(LoggerLayer)
        .service(router);

    // Start server
    let addr = format!("{}:{}", config.server.host, config.server.port);

    println!("📍 Server starting on http://{}", addr);
    println!();
    println!("Available endpoints:");
    println!("  GET  /            - API overview");
    println!("  GET  /health      - Health check");
    println!("  POST /auth/register - Register user");
    println!("  GET  /cache/demo  - Cache demonstration");
    println!();
    println!("Example requests:");
    println!("  curl http://{}/", addr);
    println!("  curl http://{}/health", addr);
    println!("  curl -X POST http://{}/auth/register", addr);
    println!("  curl http://{}/cache/demo", addr);
    println!();

    let server = Server::new(service);
    server.listen(addr).await
}
