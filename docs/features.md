# Toxi Features

This document provides a comprehensive overview of all features available in Toxi.

## Core Features

### Request Handling
Toxi provides flexible request handling with multiple extractor types. A
handler takes up to twelve extractors, or the raw `Request` on its own, not
both.

#### JSON Extractor
The `Json<T>` extractor handles JSON request bodies:

```rust
use toxi::prelude::*;

#[derive(Serialize, Deserialize)]
struct CreateUser {
    name: String,
    email: String,
}

async fn create_user(Json(payload): Json<CreateUser>) -> Result<Response> {
    // payload contains deserialized JSON
    Ok(Response::json(&payload))
}
```

#### Query Parameters Extractor
The `Query<T>` extractor handles URL query parameters:

```rust
use toxi::prelude::*;

#[derive(Deserialize)]
struct Pagination {
    page: Option<u32>,
    limit: Option<u32>,
}

async fn list_users(Query(params): Query<Pagination>) -> Result<Response> {
    let page = params.page.unwrap_or(1);
    let limit = params.limit.unwrap_or(10);

    Ok(toxi::json_response!({ "page": page, "limit": limit }))
}
```

#### Path Parameters Extractor
The `Path<T>` extractor handles URL path parameters (routes use `:name`
segments, such as `/users/:id`):

```rust
use toxi::prelude::*;

#[derive(Deserialize)]
struct UserId {
    id: u64,
}

async fn get_user(Path(params): Path<UserId>) -> Result<Response> {
    Ok(toxi::json_response!({ "id": params.id }))
}

// a single segment can also be taken directly
async fn get_post(Path(id): Path<i64>) -> Result<Response> {
    Ok(toxi::json_response!({ "id": id }))
}
```

#### Form Data Extractor
The `Form<T>` extractor handles `application/x-www-form-urlencoded` data:

```rust
use toxi::prelude::*;

#[derive(Deserialize)]
struct LoginForm {
    username: String,
    password: String,
}

async fn login_handler(Form(login_data): Form<LoginForm>) -> Result<Response> {
    // login_data contains the deserialized form data
    Ok(toxi::json_response!({
        "message": "Login successful",
        "username": login_data.username
    }))
}
```

#### Cookies Extractor
The `Cookies` extractor provides access to request cookies:

```rust
use toxi::prelude::*;

async fn handler(cookies: Cookies) -> Result<Response> {
    if let Some(session_id) = cookies.get("session_id") {
        // use the session id
        println!("session id: {}", session_id);
    }

    // check if cookie exists
    if cookies.contains_key("remember_me") {
        println!("remember me cookie present");
    }

    // iterate through all cookies
    for (name, value) in cookies.iter() {
        println!("{}: {}", name, value);
    }

    Ok(toxi::json_response!({ "status": "ok" }))
}
```

#### Raw Body Extractor
The `RawBody<T>` extractor allows access to raw request body data:

```rust
use toxi::prelude::*;

// extract as string (the body must be UTF-8)
async fn webhook_handler(RawBody(raw_body): RawBody<String>) -> Result<Response> {
    println!("received webhook with {} characters", raw_body.len());
    Ok(Response::text("webhook received"))
}

// extract as bytes
async fn binary_handler(RawBody(bytes): RawBody<bytes::Bytes>) -> Result<Response> {
    println!("received {} bytes", bytes.len());
    Ok(Response::text("binary data received"))
}
```

### State Management
The `State<T>` extractor reads application state registered with
`router.with_state(...)`:

```rust
use toxi::prelude::*;
use std::sync::Arc;

struct AppState {
    app_name: String,
}

async fn handler(State(state): State<Arc<AppState>>) -> Result<Response> {
    Ok(toxi::json_response!({ "app": state.app_name }))
}

let mut router = Router::new();
router.with_state(Arc::new(AppState { app_name: "demo".to_string() }));
router.get("/", handler);
```

## Advanced Features

### API Versioning
Toxi supports multiple approaches to API versioning to maintain backward compatibility while evolving your API.

#### URL-based Versioning
```rust
use toxi::prelude::*;

async fn list_users_v1() -> Response { Response::text("v1 users") }
async fn create_user_v1() -> Response { Response::text("v1 created") }
async fn list_users_v2() -> Response { Response::text("v2 users") }
async fn create_user_v2() -> Response { Response::text("v2 created") }

let mut router = Router::new();

// version 1 api
router.get("/api/v1/users", list_users_v1);
router.post("/api/v1/users", create_user_v1);

// version 2 api
router.get("/api/v2/users", list_users_v2);
router.post("/api/v2/users", create_user_v2);
```

#### Header-based Versioning
```rust
use toxi::prelude::*;

async fn handle_v1_api(_req: Request) -> Result<Response> { Ok(Response::text("v1")) }
async fn handle_v2_api(_req: Request) -> Result<Response> { Ok(Response::text("v2")) }

async fn versioned_handler(req: Request) -> Result<Response> {
    let version = req.headers()
        .get("accept")
        .and_then(|hv| hv.to_str().ok())
        .map(|s| if s.contains("version=2") { 2 } else { 1 }) // default version 1
        .unwrap_or(1);

    match version {
        1 => handle_v1_api(req).await,
        2 => handle_v2_api(req).await,
        _ => Err(Error::BadRequest("unsupported api version".to_string())),
    }
}
```

#### Query Parameter Versioning
```rust
use toxi::prelude::*;

#[derive(Deserialize)]
struct ApiVersionQuery {
    version: Option<u32>,
}

async fn handle_v1_api() -> Result<Response> { Ok(Response::text("v1")) }
async fn handle_v2_api() -> Result<Response> { Ok(Response::text("v2")) }

async fn query_versioned_handler(Query(params): Query<ApiVersionQuery>) -> Result<Response> {
    let version = params.version.unwrap_or(1);

    match version {
        1 => handle_v1_api().await,
        2 => handle_v2_api().await,
        _ => Err(Error::BadRequest("unsupported api version".to_string())),
    }
}
```

`toxi::VersionedRouter` and `toxi::ApiVersion` package the same idea: one
`Router` per version, picked from a `/v2/` path segment, an
`accept: ...;version=2` header or a `?version=2` parameter, in that order.

### Background Jobs
Toxi includes a background job system (feature `queue`) for processing tasks
asynchronously, with retries, backoff and a dead letter queue.

#### Job Definition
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
        // send email logic here
        println!("email sent to: {} ({})", self.recipient, self.subject);
        Ok(())
    }

    // a fixed name keeps queued jobs valid if the type moves
    fn name() -> &'static str {
        "email"
    }
}
```

#### Queue Usage
```rust
# use toxi::queue::{Job, JobResult};
# #[derive(serde::Serialize, serde::Deserialize)]
# struct EmailJob { recipient: String, subject: String, body: String }
# #[async_trait::async_trait]
# impl Job for EmailJob { async fn perform(&self) -> JobResult { Ok(()) } }
use std::sync::Arc;
use std::time::Duration;
use toxi::queue::{job::JobWrapper, Queue, Worker};

async fn example_job_queue() -> Result<(), Box<dyn std::error::Error>> {
    // create a queue; PostgresBackend and RedisBackend survive a restart
    let queue = Arc::new(Queue::memory());

    // create a job
    let email_job = EmailJob {
        recipient: "user@example.com".to_string(),
        subject: "welcome!".to_string(),
        body: "thank you for joining us.".to_string(),
    };

    // enqueue the job
    queue.enqueue(JobWrapper::new(&email_job)?).await?;

    // process jobs in the background
    let worker = Worker::new(queue.clone())
        .register::<EmailJob>()
        .poll_interval(Duration::from_millis(20))
        .spawn();

    tokio::time::sleep(Duration::from_millis(200)).await;
    worker.shutdown().await;

    Ok(())
}
# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> { example_job_queue().await }
```

#### Scheduled Jobs (Cron)
```rust
use std::sync::Arc;
use toxi::queue::{job::JobWrapper, Job, JobResult, Queue};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct DailyReportJob;

#[async_trait::async_trait]
impl Job for DailyReportJob {
    async fn perform(&self) -> JobResult {
        // generate daily report
        Ok(())
    }
}

async fn schedule_cron_jobs() -> Result<(), Box<dyn std::error::Error>> {
    let queue = Arc::new(Queue::memory());

    // six fields, seconds first: every day at 00:00 UTC
    let nightly = JobWrapper::new(&DailyReportJob)?.with_cron("0 0 0 * * *".to_string())?;
    queue.enqueue(nightly).await?;

    // a worker runs it when due, and queues the next run after each success
    Ok(())
}
# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> { schedule_cron_jobs().await }
```

`JobWrapper::with_delay(duration)` runs a job once after a delay.

### Real-time Features
Toxi provides real-time communication capabilities through WebSockets and Server-Sent Events (SSE).

#### WebSocket Support
`WebSocketUpgrade` performs the handshake (frames need the `ws` feature), and
`toxi::realtime::WebSocketManager` (feature `realtime`) fans messages out to
connected clients:

```rust,no_run
use std::sync::Arc;
use toxi::prelude::*;
use toxi::realtime::Message as Broadcast;
use toxi::ws::Message;

async fn websocket_handler(
    ws: WebSocketUpgrade,
    State(ws_manager): State<Arc<WebSocketManager>>,
) -> Result<Response> {
    Ok(ws.on_upgrade_socket(move |mut socket, _extensions| async move {
        // handle websocket messages
        while let Some(msg) = socket.recv().await {
            match msg {
                Ok(Message::Text(text)) => {
                    // echo the message back
                    if socket.send(Message::text(format!("echo: {}", text.as_str()))).await.is_err() {
                        break;
                    }

                    // broadcast to all connected clients
                    let _ = ws_manager.broadcast(Broadcast::text(text.as_str())).await;
                }
                Ok(Message::Close(_)) => break,
                Ok(_) => {}
                Err(e) => {
                    println!("websocket error: {}", e);
                    break;
                }
            }
        }
    }))
}

let mut router = Router::new();
router.with_state(Arc::new(WebSocketManager::new()));
router.get("/ws", websocket_handler);
```

#### Server-Sent Events (SSE)
```rust
use std::time::Duration;
use toxi::prelude::*;
use toxi::realtime::SseEvent;

async fn sse_handler(_req: Request) -> Result<Response> {
    let (tx, body) = Body::channel();

    tokio::spawn(async move {
        for data in ["connected", "message 1", "message 2"] {
            if tx.send(SseEvent::new(data).to_sse_string()).await.is_err() {
                break; // client went away
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    });

    // text/event-stream, no-cache, and no proxy buffering
    Ok(Response::event_stream(body))
}
```

## Error Handling

### Error Types
Each `toxi::Error` variant carries a message and maps to an HTTP status code:

- `Error::BadRequest(String)`: 400 Bad Request
- `Error::Unauthorized(String)`: 401 Unauthorized
- `Error::Forbidden(String)`: 403 Forbidden
- `Error::NotFound(String)`: 404 Not Found
- `Error::MethodNotAllowed(String)`: 405 Method Not Allowed
- `Error::Conflict(String)`: 409 Conflict
- `Error::PayloadTooLarge(String)`: 413 Payload Too Large
- `Error::Validation(String)`: 422 Unprocessable Entity
- `Error::RateLimited(String)`: 429 Too Many Requests
- `Error::InternalServerError(String)`: 500 Internal Server Error
- `Error::ServiceUnavailable(String)`: 503 Service Unavailable

#### HTTP Status Code Mapping
`Error::status_code()` gives the status for any variant:

```rust
use toxi::prelude::*;

assert_eq!(Error::NotFound("user 7".to_string()).status_code(), StatusCode::NOT_FOUND);
assert_eq!(Error::Validation("bad".to_string()).status_code(), StatusCode::UNPROCESSABLE_ENTITY);
assert_eq!(Error::RateLimited("slow down".to_string()).status_code(), StatusCode::TOO_MANY_REQUESTS);
assert!(Error::Conflict("taken".to_string()).is_client_error());
```

A handler that returns `Err` gets a response with that status and a
`{"error": "..."}` JSON body. For 5xx errors the message is replaced by the
status text outside development (`TOXI_ENV=development`), so internal detail
does not leak to clients.

#### Usage Example
```rust
use toxi::prelude::*;

#[derive(Deserialize)]
struct CreateUserRequest {
    name: String,
    email: String,
}

fn user_exists(_email: &str) -> bool {
    false
}

async fn create_user(Json(payload): Json<CreateUserRequest>) -> Result<Response> {
    // validate input
    if payload.name.trim().is_empty() {
        return Err(Error::Validation("name cannot be empty".to_string()));
    }

    // check for duplicates
    if user_exists(&payload.email) {
        return Err(Error::Conflict("email already exists".to_string()));
    }

    // create user...
    Ok(toxi::json_response!({ "name": payload.name, "email": payload.email })
        .with_status(StatusCode::CREATED))
}
```

## Security and Integrations

### Security Features
- Authentication: JWT, sessions, OAuth2 and API keys (`toxi::auth`)
- Two-factor authentication (TOTP), with replay protection and attempt limits
- Role-based access control (RBAC) backed by the database
- Rate limiting with a sliding window (`toxi::middleware::RateLimiter`)
- CSRF protection (`CsrfLayer`) and security headers (`SecurityHeadersLayer`)
- HTML sanitization and escaping against XSS (`toxi::security`, feature `security`)
- Argon2id password hashing

### Integration Capabilities
- Background job queues with in-memory, PostgreSQL and Redis backends (`queue`)
- Caching (`cache`), email (`mail`) and file storage with an S3 backend (`storage-s3`)
- GraphQL (`graphql`), OpenAPI generation (`openapi`) and plugins (`plugin`)
- An outbound HTTP client (`client`) and gRPC (`grpc`)
