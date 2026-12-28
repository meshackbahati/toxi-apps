# Features

This chapter collects the features of the Toxi framework into a single overview.

## Core Features

### 1. High-Performance Web Server
- Built on top of Hyper and Tokio for async/await support
- Supports HTTP/1.1 and HTTP/2, and HTTP/3 behind the `http3` feature
- Zero-copy transfers for optimal performance
- Concurrent request handling with async runtime

```rust,no_run
use toxi::prelude::*;

async fn hello_world(_req: Request) -> Result<Response> {
    Ok(Response::text("Hello, World!"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/", hello_world);

    Server::new(router).listen("127.0.0.1:3000").await
}
```

### 2. Type-Safe Request Handling
- Strongly typed request extractors
- Extractors checked against the handler signature at compile time
- Automatic serialization/deserialization with Serde
- Error handling with custom error types

```rust
use toxi::prelude::*;

#[derive(Serialize, Deserialize)]
struct QueryParams {
    page: Option<u32>,
    limit: Option<u32>,
}

// route: /users/:user_id
async fn api_handler(
    Path(user_id): Path<u32>,
    Query(params): Query<QueryParams>,
    Json(payload): Json<Value>,
) -> Result<Response> {
    Ok(toxi::json_response!({
        "user_id": user_id,
        "query_params": params,
        "payload": payload
    }))
}
```

### 3. Comprehensive Response System
- Multiple response types (JSON, HTML, text, etc.)
- Consistent API with `Response::method()` pattern
- Template engine integration
- Proper HTTP status codes

```rust
use toxi::prelude::*;

async fn various_responses(_req: Request) -> Result<Response> {
    // JSON response
    let json_resp = toxi::json_response!({ "type": "json" });

    // HTML response
    let html_resp = Response::html("<h1>Hello HTML</h1>");

    // Text response, with a status
    let text_resp = Response::text("Plain text").with_status(StatusCode::ACCEPTED);

    // Empty responses
    let ok_resp = Response::ok();
    let no_content_resp = Response::no_content();

    let _ = (html_resp, text_resp, ok_resp, no_content_resp);
    // Return one of them
    Ok(json_resp)
}
```

## Advanced Features

### 4. Database ORM
- Model definitions with derive macros
- Type-safe database operations
- Relationship management
- Migrations and schema management
- Validation and lifecycle hooks

```rust,no_run
use toxi::prelude::*;

#[derive(Model, sqlx::FromRow, Deserialize)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    #[validate(email)]
    pub email: String,
    pub name: String,
    pub created_at: i64, // filled in on create
}

async fn user_operations(db: &DbPool) -> AnyResult<()> {
    // Create
    let mut user = User {
        id: 0,
        email: "john@example.com".to_string(),
        name: "John Doe".to_string(),
        created_at: 0,
    };
    user.save(db).await?; // validates, then inserts

    // Read
    let users = User::all(db).await?;
    println!("{} users", users.len());

    // Update
    if let Some(mut user) = User::query().filter_eq("email", "john@example.com").fetch_one(db).await? {
        user.name = "John Updated".to_string();
        user.save(db).await?;

        // Delete
        user.delete(db).await?;
    }

    Ok(())
}
```

### 5. Authentication & Authorization
- JWT token support
- Session-based authentication
- API key authentication
- OAuth2 integration
- Role-based access control (RBAC)
- Two-factor authentication (2FA)

```rust,no_run
use toxi::prelude::*;
use toxi::auth::middleware::AuthLayer;
use toxi::auth::Claims;

// JWT authentication: AuthLayer refuses requests without a valid bearer token
async fn me(req: Request) -> Result<Response> {
    let claims = req
        .extensions()
        .get::<Claims>()
        .ok_or_else(|| Error::Unauthorized("Missing token".to_string()))?;
    Ok(Response::text(claims.sub.clone()))
}

fn protected(router: Router, secret: String) -> impl Clone {
    ServiceBuilder::new()
        .layer(AuthLayer::new(secret))
        .service(router)
}
# fn main() { let mut r = Router::new(); r.get("/me", me); let _ = protected(r, "s".into()); }
```

### 6. Middleware System
- Service-wide layers (`ServiceBuilder`) and per-router layers (`Router::layer`)
- Request/response modification
- Cross-cutting concerns
- Built-in middleware for common tasks

```rust,no_run
use toxi::prelude::*;
use toxi::middleware::{LoggerLayer, RequestIdLayer, SecurityHeadersLayer};

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/", || async { Response::text("hi") });

    // logging and headers as layers, the first is the outermost
    let service = ServiceBuilder::new()
        .layer(RequestIdLayer::new())
        .layer(LoggerLayer)
        .layer(SecurityHeadersLayer::with_defaults())
        .service(router);

    // CORS is a server setting, preflights included
    Server::new(service)
        .with_cors(CorsConfig::permissive())
        .listen("127.0.0.1:3000")
        .await
}
```

### 7. Template Engine
- Server-side template rendering
- Template inheritance and composition
- Context variable binding
- Direct integration with Response system

```rust,no_run
use std::sync::Arc;
use toxi::prelude::*;
use toxi::template::{Context, TemplateContext};

async fn template_example(State(templates): State<Arc<TemplateContext>>) -> Result<Response> {
    let mut context = Context::new();
    context.set("title", "Welcome Page");
    context.set("greeting", "Hello!");
    context.set("name", "User");
    context.set("items", vec!["Feature 1", "Feature 2", "Feature 3"]);

    // Render templates/welcome.html (values are HTML escaped)
    let html = templates
        .render("welcome.html", &context)
        .map_err(|e| Error::InternalServerError(e.to_string()))?;

    Ok(Response::html(html))
}

let mut router = Router::new();
router.with_state(Arc::new(TemplateContext::new("templates")));
router.get("/", template_example);
```

### 8. Background Jobs & Queues
- Asynchronous job processing
- Multiple backend support (Redis, PostgreSQL, memory)
- Job scheduling and retries
- Worker management

```rust
use std::sync::Arc;
use std::time::Duration;
use toxi::queue::{job::JobWrapper, Job, JobResult, Queue, Worker};

// Define a job
#[derive(serde::Serialize, serde::Deserialize)]
struct EmailJob {
    recipient: String,
    subject: String,
    body: String,
}

#[async_trait::async_trait]
impl Job for EmailJob {
    async fn perform(&self) -> JobResult {
        // Send email logic here
        println!("Sending email to {} with subject: {}",
                 self.recipient, self.subject);
        Ok(())
    }
}

async fn queue_example() -> Result<(), Box<dyn std::error::Error>> {
    // Create a queue
    let queue = Arc::new(Queue::memory());

    // Enqueue a job
    let email_job = EmailJob {
        recipient: "user@example.com".to_string(),
        subject: "Welcome!".to_string(),
        body: "Thank you for joining.".to_string(),
    };

    queue.enqueue(JobWrapper::new(&email_job)?).await?;

    // Start a worker
    let worker = Worker::new(queue.clone())
        .register::<EmailJob>()
        .poll_interval(Duration::from_millis(20))
        .spawn();

    tokio::time::sleep(Duration::from_millis(200)).await;
    worker.shutdown().await;

    Ok(())
}
# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> { queue_example().await }
```

### 9. Real-time Features
- WebSocket support
- Server-Sent Events (SSE)
- Pub/Sub messaging
- Live updates and notifications

```rust,no_run
use toxi::prelude::*;
use toxi::realtime::SseEvent;
use toxi::ws::Message;

async fn websocket_handler(ws: WebSocketUpgrade) -> Result<Response> {
    Ok(ws.on_upgrade_socket(|mut socket, _extensions| async move {
        while let Some(Ok(msg)) = socket.recv().await {
            match msg {
                Message::Text(text) => {
                    println!("Received: {}", text.as_str());
                    // Echo back
                    let reply = Message::text(format!("Echo: {}", text.as_str()));
                    if socket.send(reply).await.is_err() {
                        break;
                    }
                }
                Message::Binary(data) => {
                    println!("Received binary: {} bytes", data.len());
                    if socket.send(Message::Binary(data)).await.is_err() {
                        break;
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
    }))
}

async fn sse_example(_req: Request) -> Result<Response> {
    let (tx, body) = Body::channel();

    tokio::spawn(async move {
        let hello = SseEvent::new("Connected").event("connection");
        if tx.send(hello.to_sse_string()).await.is_err() {
            return;
        }
        // Send periodic updates until the client goes away
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            let update = SseEvent::new("Update").event("data");
            if tx.send(update.to_sse_string()).await.is_err() {
                break;
            }
        }
    });

    Ok(Response::event_stream(body))
}
```

WebSocket frames need the `ws` feature; `toxi::realtime` (feature
`realtime`) adds `WebSocketManager` for broadcasting, rooms and pub/sub.

### 10. File Upload & Storage
- Multipart form handling
- File validation and sanitization
- Storage backends: local disk and S3 (`toxi::storage`, features `storage` and `storage-s3`)
- Streaming uploads for large files

Needs the `multipart` feature.

```rust,no_run
use toxi::prelude::*;

async fn upload_handler(mut form: Multipart) -> Result<Response> {
    let mut saved = Vec::new();

    while let Some(field) = form.next_field().await? {
        // save_in writes under a name with no directory part, so the
        // client chooses the characters and never the destination.
        if field.file_name().is_some() {
            let path = field.save_in("uploads").await?;
            saved.push(path.display().to_string());
        }
    }

    Ok(toxi::json_response!({ "status": "uploaded", "files": saved }))
}
```

A field's bytes arrive in chunks, so `save_in` never holds the file in
memory. `Field::chunk` hands them over one at a time for anything else;
`Field::text` and `Field::bytes` collect a field whose size is bounded by
`Limits`. The server's `with_body_limit` governs the request as a whole.

### 11. Security Features
- Rate limiting
- CSRF protection
- XSS prevention
- SQL injection prevention (bound parameters in the ORM and `toxi::db::query`)
- Input validation
- Secure headers

```rust,no_run
use std::sync::LazyLock;
use toxi::prelude::*;
use toxi::middleware::{CsrfLayer, RateLimitConfig, RateLimiter, SecurityHeadersLayer};

static LIMITER: LazyLock<RateLimiter> =
    LazyLock::new(|| RateLimiter::new(RateLimitConfig::default()));

async fn handler(req: Request) -> Result<Response> {
    // Rate limiting, 60 a minute per client by default
    let client = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown");
    if !LIMITER.check(client, "handler").await {
        return Err(Error::RateLimited("slow down".to_string()));
    }
    Ok(Response::text("ok"))
}

fn secured(router: Router) -> impl Clone {
    // nosniff, x-frame-options, CSP, HSTS... plus CSRF tokens on unsafe methods
    ServiceBuilder::new()
        .layer(SecurityHeadersLayer::with_defaults())
        .layer(CsrfLayer::with_defaults())
        .service(router)
}
# fn main() { let mut r = Router::new(); r.get("/", handler); let _ = secured(r); }
```

## More Features

### 12. Configuration Management
- Environment-based configuration
- Multiple configuration sources: `toxi.toml`, `.env` and the environment
- Type-safe configuration loading

```rust
use toxi::prelude::*;

#[derive(Deserialize)]
struct ServerSection {
    port: u16,
}

fn load_config() {
    // toxi.toml, .env and the environment, merged
    let config = Config::load().unwrap_or_default();

    // typed values by path
    let port: u16 = config.get("server.port").unwrap_or(3000);
    let server: Option<ServerSection> = config.get("server");

    // or straight from a variable
    let database_url = config.var_or("DATABASE_URL", "sqlite::memory:");

    let _ = (port, server, database_url, config.is_production());
}
# load_config();
```

A value in `toxi.toml` can name a variable instead of holding one
(`url = "$DATABASE_URL"`, `port = "${PORT:-3000}"`), so secrets stay out of
the file.

### 13. CLI Tools
- Project scaffolding
- Code generation
- Database migrations
- Development server with hot reload

```bash
# Create a new project
toxi new my-app

# Generate a model
toxi generate model User email:string name:string

# Run migrations
toxi migrate

# Start development server
toxi dev
```

### 14. Testing Utilities
- Built-in test utilities
- The `toxi-testing` crate, added as a dev-dependency
- Request builder and response assertions
- A test server that calls your router or middleware stack without opening a port

```rust
use toxi::prelude::*;
use toxi_testing::{test_router, TestRequest, TestResponse};

async fn hello_world(_req: Request) -> Result<Response> {
    Ok(Response::text("Hello, World!"))
}

async fn check_hello_world() {
    let mut router = Router::new();
    router.get("/", hello_world);
    let mut server = test_router(router);

    let raw = server.call(TestRequest::get("/").build_toxi()).await.unwrap();
    let response = TestResponse::from_toxi_response(raw).await;

    response.assert_status(StatusCode::OK);
    assert_eq!(response.text().unwrap(), "Hello, World!");
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn test_hello_world() {
        super::check_hello_world().await;
    }
}
# #[tokio::main(flavor = "current_thread")]
# async fn main() { check_hello_world().await }
```

### 15. OpenAPI Integration
- An OpenAPI 3.1 document built in code (nothing is read from the routes)
- Schemas for common Rust types through `ToSchema`
- Interactive API explorer (Swagger UI)

```rust
use toxi::prelude::*;
use toxi::openapi::{get_operation, AutoDocs, Parameter, PathItem, Response as ApiResponse, Schema};

async fn get_user(Path(id): Path<u32>) -> Result<Response> {
    Ok(toxi::json_response!({
        "id": id,
        "name": format!("User {}", id)
    }))
}

fn setup_openapi_docs() -> Router {
    let spec = OpenApiBuilder::new("Users API", "1.0.0")
        .path(
            "/users/{id}",
            PathItem::default().with_get(
                get_operation("Get a user")
                    .add_parameter(Parameter::path("id", Schema::integer()))
                    .add_response("200", ApiResponse::json("the user", Schema::object(Default::default()))),
            ),
        )
        .build();

    let mut router = Router::new();
    router.get("/users/:id", get_user);

    // Serve the document at /openapi.json and Swagger UI at /api/docs
    router.with_auto_docs(spec)
}
# let _ = setup_openapi_docs();
```

### 16. Plugin System
- Lifecycle callbacks (load, enable, startup, shutdown)
- Hooks for requests, auth and model events
- Plugins compiled in, or loaded from a shared library

```rust
use toxi_plugin::{HookResult, Plugin, PluginHook, PluginInfo};

struct LoggingPlugin;

#[async_trait::async_trait]
impl Plugin for LoggingPlugin {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("logging", "Logging", "1.0.0", "logs requests", "you")
    }

    async fn on_startup(&self) -> toxi::Result<()> {
        println!("Logging plugin initialized");
        Ok(())
    }

    async fn hook(&self, hook: PluginHook) -> HookResult {
        match hook {
            PluginHook::PreRequest { method, path } => {
                println!("Processing request: {} {}", method, path);
            }
            PluginHook::PostResponse { status, .. } => {
                println!("Sending response: {}", status);
            }
            _ => {}
        }
        HookResult::Continue
    }
}
```

A plugin is told that something happened and answers with a `HookResult`;
it is not handed the router, request or response. `PluginManager` registers,
enables and drives them. `Plugin`, `PluginInfo` and `PluginManager` are in the
prelude with the `plugin` feature; `PluginHook` and `HookResult` come from the
`toxi-plugin` crate.

## Summary

Toxi is a comprehensive web framework that combines:

- **Performance**: Built on async/await with Hyper and Tokio
- **Safety**: Type-safe request handling with compile-time validation
- **Flexibility**: Extensible architecture with middleware and plugins
- **Security**: Built-in security features and best practices
- **Productivity**: Rich ecosystem with ORM, authentication, etc.
- **Scalability**: Designed for high-concurrency applications

The framework provides everything needed to build modern web applications, from basic routing to enterprise-level features like authentication, real-time communication, and background jobs.