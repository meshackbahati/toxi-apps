# API Reference

This document provides a comprehensive reference for all Toxi framework APIs.

## Core Module

### Router

The Router handles incoming HTTP requests and maps them to appropriate handlers.

```rust
use toxi::prelude::*;

async fn handler() -> Response {
    Response::text("hi")
}

let mut router = Router::new();

// HTTP method routes
router.get("/items", handler);
router.post("/items", handler);
router.put("/items/:id", handler);
router.delete("/items/:id", handler);
router.patch("/items/:id", handler);
```

A `HEAD` request is answered by the `GET` handler. Registering the same
method and path twice keeps the last one.

**Path Parameters**: Use `:name` syntax for named parameters

```rust
use toxi::prelude::*;
use std::collections::HashMap;

async fn handler(Path(params): Path<HashMap<String, String>>) -> Response {
    Response::text(format!("{params:?}"))
}

let mut router = Router::new();
router.get("/users/:id", handler);  // Captures as "id"
router.get("/users/:user_id/posts/:post_id", handler);  // Captures "user_id" and "post_id"
```

**Wildcards**: Use `*name` as the last segment to capture the rest of the path

```rust
use toxi::prelude::*;

async fn handler(Path(rest): Path<String>) -> Response {
    Response::text(rest)
}

let mut router = Router::new();
router.get("/files/*path", handler);  // Matches /files/anything/here
```

A literal segment beats a `:param`, which beats a `*`, regardless of
registration order.

### Server

The Server handles HTTP connections and dispatches requests to the router.

```rust,no_run
use toxi::prelude::*;

async fn serve(router: Router) -> Result<()> {
    let server = Server::new(router);
    server.listen("127.0.0.1:3000").await?;
    Ok(())
}
```

`listen` takes a `"host:port"` string, a port number, a `(host, port)`
tuple or a `SocketAddr`. `Server::new(router).bind(addr).run()` does the
same in builder form, and `run()` without `bind` takes the host and port
from `Config::load()`. Other builder methods: `with_cors(CorsConfig)`,
`with_body_limit(bytes)` (10 MB by default), `workers(n)`,
`max_connections(n)` (a total for the process), `shutdown_timeout(d)` and
`with_http_version(HttpVersion)`.

### Request/Response Types

- `Request`: Alias for `ToxiRequest`, which is `http::Request<Body>`
- `Response`: Alias for `ToxiResponse`, a wrapper around `http::Response<Body>` that derefs to it
- `Body`: Toxi's own body type: `Body::empty()`, `Body::from(bytes, string or vec)`, `Body::channel()` for streaming
- `Result<T>`: Type alias for `std::result::Result<T, Error>`

## Extractors

Extractors implement `FromRequest` trait to extract data from requests.
A handler takes up to twelve of them, or the raw `Request`, not both.

### Json<T>

Extracts and deserializes JSON from request body.

```rust
use toxi::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
struct CreateUser {
    name: String,
    email: String,
}

async fn create_user(Json(payload): Json<CreateUser>) -> Result<Response> {
    // payload contains deserialized JSON
    Ok(Response::json(payload))
}
```

### Query<T>

Extracts and deserializes query parameters.

```rust
use toxi::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Pagination {
    page: Option<u32>,
    limit: Option<u32>,
}

async fn list_users(Query(params): Query<Pagination>) -> Result<Response> {
    let page = params.page.unwrap_or(1);
    let limit = params.limit.unwrap_or(10);

    Ok(Response::json(json!({ "page": page, "limit": limit })))
}
```

### Path<T>

Extracts and deserializes path parameters.

```rust
use toxi::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct UserId {
    id: u64,
}

async fn get_user(Path(params): Path<UserId>) -> Result<Response> {
    Ok(Response::json(json!({ "id": params.id })))
}
```

### State<T>

Extracts application state stored with `router.with_state(...)`.

```rust
use toxi::prelude::*;
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    db_url: String,
}

async fn handler(State(state): State<Arc<AppState>>) -> Result<Response> {
    Ok(Response::json(json!({ "db_url": state.db_url })))
}

let mut router = Router::new();
router.with_state(Arc::new(AppState { db_url: "sqlite::memory:".into() }));
router.get("/", handler);
```

The others: `Form<T>` (URL-encoded body), `Cookies`, `RawBody<T>` (the
body as `String`, `Bytes` or `Vec<u8>`), `WebSocketUpgrade`, and `Multipart` with the `multipart`
feature.

## Error Handling

### Error Types

`toxi::Error` has one variant per status, each carrying a message:

| Variant | Status |
|---|---|
| `BadRequest(String)` | 400 |
| `Unauthorized(String)` | 401 |
| `Forbidden(String)` | 403 |
| `NotFound(String)` | 404 |
| `MethodNotAllowed(String)` | 405 |
| `Conflict(String)` | 409 |
| `PayloadTooLarge(String)` | 413 |
| `Validation(String)` | 422 |
| `RateLimited(String)` | 429 |
| `InternalServerError(String)` | 500 |
| `ServiceUnavailable(String)` | 503 |

It also converts from `hyper::Error`, `std::io::Error`, `http::Error`
(all 500) and `serde_json::Error` (400). `Error::internal(err)` wraps any
other error as a 500 and `Error::with_status(status, err)` with a status
of your choice. `type Result<T> = std::result::Result<T, Error>;`

### Error Responses

```rust
use toxi::prelude::*;

fn resource_exists() -> bool { true }
fn valid_input() -> bool { true }

// In handlers, return appropriate errors
async fn handler(_req: Request) -> Result<Response> {
    // This will return a 404 Not Found
    if !resource_exists() {
        return Err(Error::NotFound("no such resource".to_string()));
    }

    // This will return a 400 Bad Request
    if !valid_input() {
        return Err(Error::BadRequest("Invalid input".to_string()));
    }

    // This will return a 500 Internal Server Error
    let data = std::fs::read_to_string("data.json")?;

    Ok(Response::text(data))
}
```

## Response Utilities

### Creating Responses

```rust
use toxi::prelude::*;
use toxi::json_response;

// JSON response
let json_resp = json_response!({ "key": "value" });

// HTML response
let html_resp = Response::html("<h1>Hello</h1>");

// Text response
let text_resp = Response::text("Plain text");

// 200 with an empty body, and 204
let ok = Response::ok();
let none = Response::no_content();

// Any status
let created = Response::json(json!({ "id": 7 })).with_status(StatusCode::CREATED);
assert_eq!(created.status(), StatusCode::CREATED);
```

## Database Module

### Model Definition

`Model` needs sqlx's `FromRow` beside it, and `sqlx` as a direct
dependency of your crate.

```rust
use toxi::prelude::*;
use sqlx::FromRow;

#[derive(Model, FromRow, Serialize, Deserialize, Clone)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,  // Enables soft deletes
}
```

### Model Operations

```rust,no_run
use toxi::prelude::*;
use sqlx::FromRow;

#[derive(Model, FromRow, Clone)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}

async fn demo(db: &DbPool) -> DbResult<()> {
    // Create
    let mut user = User {
        id: 0,  // Will be set by database
        name: "John".to_string(),
        email: "john@example.com".to_string(),
        created_at: 0,  // Set automatically
        updated_at: 0,  // Set automatically
        deleted_at: None,
    };

    user.create(db).await?;

    // Read
    let found = User::find(db, 1).await?;  // Returns Option<User>
    let all_users = User::all(db).await?;  // Returns Vec<User>

    // Update
    user.name = "Jane".to_string();
    user.update(db).await?;

    // Delete (soft delete if deleted_at field exists)
    user.delete(db).await?;

    // Force delete (hard delete)
    user.force_delete(db).await?;
    Ok(())
}
```

### Database Connections

```rust,no_run
use toxi::db::{DbPool, PoolOptions};

async fn connect() -> toxi::db::Result<()> {
    // Basic connection
    let db = DbPool::connect("sqlite::memory:").await?;

    // Connection with options
    let options = PoolOptions {
        max_connections: 20,
        min_connections: 2,
        connect_timeout: std::time::Duration::from_secs(30),
        idle_timeout: Some(std::time::Duration::from_secs(600)),
        ..PoolOptions::default()
    };

    let db = DbPool::connect_with_options("postgresql://...", options).await?;
    Ok(())
}
```

`PoolOptions` also has `connect_retries` (0 by default) and
`connect_retry_delay` (one second).

## Authentication Module

### JWT Authentication

```rust
use toxi::auth::{JwtManager, create_token, verify_token, Claims};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create JWT manager
    let jwt_manager = JwtManager::new("your-secret-key".to_string());

    // Create token, valid for seven days
    let claims = Claims::new("user-id".to_string(), 7 * 24 * 3600)
        .with_roles(vec!["admin".to_string()]);
    let token = jwt_manager.generate_token(&claims)?;

    // Verify token
    let verified_claims = jwt_manager.verify(&token)?;
    assert_eq!(verified_claims.sub, "user-id");

    // Or the free functions, which take the secret each time
    let token = create_token("user-id".to_string(), "your-secret-key", 3600)?;
    let claims = verify_token(&token, "your-secret-key")?;
    assert!(!claims.has_role("admin"));
    Ok(())
}
```

### Password Hashing

```rust
use toxi::auth::{hash_password, verify_password};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Hash password
    let password_hash = hash_password("user-password")?;

    // Verify password
    if verify_password("user-password", &password_hash)? {
        println!("Password is correct");
    }
    Ok(())
}
```

### API Keys

Keys live in an `api_keys` table. Only the SHA-256 hash is stored; the
plain key is returned once, at creation.

```rust,no_run
use toxi::auth::ApiKey;
use toxi::db::DbPool;

async fn demo(db: &DbPool, user_id: i64) -> toxi::db::Result<()> {
    // Generate API key
    let (api_key, key_value) = ApiKey::create_for_user(db, user_id, "description", None).await?;
    println!("give this to the user once: {key_value}");

    // Look up and verify an incoming key
    if let Some(found) = ApiKey::verify_key(db, &key_value).await? {
        assert_eq!(found.id, api_key.id);
        println!("Valid API key");
    }
    Ok(())
}
```

## Middleware

### Using Built-in Middleware

```rust
use toxi::prelude::*;
use toxi_middleware::CompressLayer;

async fn handler() -> Response { Response::text("hi") }

let mut router = Router::new();
router.get("/", handler);

let service = ServiceBuilder::new()
    .layer(LoggerLayer)                    // Request/response logging
    .layer(CompressLayer::new())           // Response compression
    .service(router);

// CORS goes on the server, so it reaches error responses too
let server = Server::new(service).with_cors(CorsConfig::permissive());
```

### Custom Middleware

```rust
use tower::{Layer, Service};
use futures::future::BoxFuture;
use http::{Request, Response};

// Custom middleware implementation
#[derive(Clone)]
pub struct CustomMiddleware<S> {
    inner: S,
}

impl<S, ReqBody, ResBody> Service<Request<ReqBody>> for CustomMiddleware<S>
where
    S: Service<Request<ReqBody>, Response = Response<ResBody>> + Clone + Send + 'static,
    S::Future: Send + 'static,
    S::Error: Send,
    ReqBody: Send + 'static,
    ResBody: Send + 'static,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = BoxFuture<'static, Result<Self::Response, Self::Error>>;

    fn poll_ready(&mut self, cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<ReqBody>) -> Self::Future {
        // Pre-processing
        let clone = self.inner.clone();
        let mut inner = std::mem::replace(&mut self.inner, clone);

        Box::pin(async move {
            let response = inner.call(req).await?;
            // Post-processing
            Ok(response)
        })
    }
}

// and the layer that wraps a service in it
pub struct CustomLayer;

impl<S> Layer<S> for CustomLayer {
    type Service = CustomMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        CustomMiddleware { inner }
    }
}
```

## Template Engine

### Template Creation and Rendering

```rust,no_run
use toxi::template::{TemplateEngine, Context};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = TemplateEngine::new();

    // Add template from string
    engine.add_template("welcome", "<h1>Hello, {{ name }}!</h1>")?;

    // Load templates from directory
    engine.load_dir("templates/")?;

    // Create context
    let mut context = Context::new();
    context.set("name", "World");

    // Render template
    let html = engine.render("welcome", &context)?;
    println!("{html}");
    Ok(())
}
```

> **Modern pattern:** Put a `TemplateContext::new("templates")` in router state. It loads the directory on the first render and keeps the compiled templates; `reload()` picks up changes from disk.

### Context Variables

```rust
use toxi::template::Context;
use toxi::prelude::json;

let mut context = Context::new();

// Simple values
context.set("title", "My Page");
context.set("count", 42);

// Objects
context.set("user", json!({
    "name": "John",
    "email": "john@example.com"
}));

// Arrays
context.set("items", vec!["apple", "banana", "cherry"]);
```

## CLI Commands

### Project Creation

```bash
# Create new project (asks for the type when run in a terminal without one)
toxi new my-project --type api

# Create specific project type
toxi new my-api --project-type api
toxi new my-fullstack --project-type fullstack
```

### Code Generation

```bash
# Generate model
toxi generate model User

# Generate controller
toxi generate controller UserController

# Generate middleware
toxi generate middleware AuthMiddleware
```

### Database Operations

```bash
# Create migration
toxi migrate create create_users_table

# Run migrations
toxi migrate run

# Revert migration
toxi migrate revert

# Check status
toxi migrate status
```

### Queue Management

```bash
# Start workers
toxi queue work --workers 4

# List queue stats
toxi queue list

# View dead letter queue
toxi queue dlq

# Clear queue
toxi queue clear
```

## Advanced Features

### API Versioning

```rust
use toxi::prelude::*;

async fn handler_v1() -> Response { Response::text("v1") }
async fn handler_v2() -> Response { Response::text("v2") }
async fn handle_v1_api(_req: Request) -> Result<Response> { Ok(Response::text("v1")) }
async fn handle_v2_api(_req: Request) -> Result<Response> { Ok(Response::text("v2")) }

let mut router = Router::new();

// URL-based versioning
router.get("/api/v1/users", handler_v1);
router.get("/api/v2/users", handler_v2);

// Header-based versioning
async fn versioned_handler(req: Request) -> Result<Response> {
    let version = req.headers()
        .get("accept")
        .and_then(|hv| hv.to_str().ok())
        .and_then(|s| {
            if s.contains("version=2") { Some(2) } else { Some(1) }
        })
        .unwrap_or(1);

    match version {
        1 => handle_v1_api(req).await,
        2 => handle_v2_api(req).await,
        _ => Err(Error::BadRequest("Unsupported API version".to_string())),
    }
}

router.get("/api/users", versioned_handler);
```

`toxi::VersionedRouter` and `toxi::ApiVersion` package the same idea: one
`Router` per version, picked from the request.

### Background Jobs

```rust
use toxi::queue::{job::JobWrapper, Job, JobResult, Queue};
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
        // send_email(&self.recipient, &self.subject, &self.body).await?;
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Enqueue job
    let queue = Queue::memory();
    let job = EmailJob {
        recipient: "user@example.com".to_string(),
        subject: "Welcome!".to_string(),
        body: "Thank you for joining.".to_string(),
    };

    queue.enqueue(JobWrapper::new(&job)?).await?;
    Ok(())
}
```

A `toxi::queue::Worker` with `.register::<EmailJob>()` picks jobs up and
runs them.

## Configuration

### Application State

```rust,no_run
use toxi::prelude::*;
use toxi::auth::JwtManager;
use toxi::template::TemplateEngine;
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    db: DbPool,
    jwt_manager: Arc<JwtManager>,
    template_engine: Arc<TemplateEngine>,
}

fn build(db: DbPool) -> Router {
    // Inject state into router
    let state = Arc::new(AppState {
        db,
        jwt_manager: Arc::new(JwtManager::new("secret".to_string())),
        template_engine: Arc::new(TemplateEngine::new()),
    });

    let mut router = Router::new();
    router.with_state(state);
    router
}
```

### Environment Variables

`Config::load()` reads `toxi.toml`, then lets these override it:
- `DATABASE_URL`: Database connection string
- `PORT` or `SERVER_PORT`: Server port (default: 3000)
- `SERVER_HOST`: Server host (default: 127.0.0.1)
- `JWT_SECRET`: Secret for `security.jwt_secret`

`RUST_LOG` sets the logging level (info, debug, warn, error) for
`tracing-subscriber`'s env filter.
