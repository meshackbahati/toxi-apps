# Core Concepts

This document explains the fundamental concepts of the Toxi web framework.

## Architecture Overview

Toxi follows a modular architecture with the following main components:

- **toxi-core**: HTTP server, routing, and basic request/response handling
- **toxi-db**: Database ORM and migrations
- **toxi-auth**: Authentication and authorization
- **toxi-middleware**: Middleware components
- **toxi-template**: Template engine
- **toxi-cli**: Command-line tools

## Request-Response Lifecycle

The typical lifecycle of a request in Toxi:

1. **Incoming Request**: HTTP request arrives at the server
2. **Middleware Processing**: Request passes through the layers stacked around the router with `ServiceBuilder`
3. **Routing**: Router matches the method and path to a handler function (layers added with `Router::layer` run here, around the matched handler)
4. **Handler Execution**: Extractors run, then the handler processes the request
5. **Response Creation**: Handler returns a response, or an error that becomes one
6. **Middleware Processing**: Response passes back through middleware
7. **Response Sent**: Server adds CORS headers if configured and sends the response back to client

## Router

The Router is responsible for mapping incoming HTTP requests to handler functions.

### Creating a Router

```rust
use toxi::prelude::*;

let mut router = Router::new();
```

### Adding Routes

```rust
use toxi::prelude::*;

async fn list_users() -> Response { Response::text("list") }
async fn create_user() -> Response { Response::text("create") }
async fn update_user() -> Response { Response::text("update") }
async fn delete_user() -> Response { Response::no_content() }
async fn partial_update() -> Response { Response::text("patch") }
async fn get_user(Path(id): Path<u64>) -> Response { Response::text(id.to_string()) }
async fn get_post(Path((user, post)): Path<(u64, u64)>) -> Response {
    Response::text(format!("{user}/{post}"))
}
async fn serve_static(Path(file): Path<String>) -> Response { Response::text(file) }

let mut router = Router::new();

// Different HTTP methods
router.get("/users", list_users);
router.post("/users", create_user);
router.put("/users/:id", update_user);
router.delete("/users/:id", delete_user);
router.patch("/users/:id", partial_update);

// Path parameters (captured and available in handlers)
router.get("/users/:id", get_user);
router.get("/users/:user_id/posts/:post_id", get_post);

// Wildcards (match the rest of the path, slashes included)
router.get("/static/*path", serve_static);
```

There is no `head` method: a `HEAD` request is served by the `GET`
handler for the same path, without the body.

### Route Matching Priority

Registration order does not matter. A literal segment beats a `:param`, and a `:param` beats a `*` catch-all, so `/users/me` is reachable whichever of these two is registered first:

```rust
use toxi::prelude::*;

async fn get_current_user() -> Response { Response::text("me") }
async fn get_user(Path(id): Path<u64>) -> Response { Response::text(id.to_string()) }

let mut router = Router::new();
router.get("/users/:id", get_user);
router.get("/users/me", get_current_user);
```

A path that exists under another method answers `405 Method Not Allowed`; anything else that matches no route answers `404 Not Found`.

## Handlers

Handlers are async functions that process requests and return responses.

### Handler Signature

```rust
use toxi::prelude::*;

async fn handler(request: Request) -> Result<Response> {
    // Process request
    let path = request.uri().path().to_string();
    Ok(Response::text(format!("Hello from {path}")))
}
```

A handler takes either the raw `Request` or up to twelve extractors (or
nothing). It returns a `Response`, or a `Result<Response, E>` for any `E`
that converts into `toxi::Error`.

### Handler with Extractors

```rust
use toxi::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct UserId {
    id: u64,
}

async fn get_user(
    Path(params): Path<UserId>
) -> Result<Response> {
    Ok(Response::json(json!({
        "id": params.id,
        "name": "User Name"
    })))
}
```

## Request and Response Types

### Request

Represents an incoming HTTP request with:

- HTTP method
- URI (path and query)
- Headers
- Body
- Extensions (for storing additional data like path params, state)

It is `http::Request<Body>`, so the usual `method()`, `uri()`,
`headers()` and `extensions()` accessors apply.

### Response

Represents an outgoing HTTP response with:

- Status code
- Headers
- Body

It wraps `http::Response<Body>` and derefs to it, so `status()` and
`headers_mut()` work on it directly.

## Response Utilities

Toxi provides utility functions to create common response types:

```rust
use toxi::prelude::*;
use toxi::json_response;

// JSON response
let json_resp = json_response!({"key": "value"});

// HTML response
let html_resp = Response::html("<h1>Hello</h1>");

// Text response
let text_resp = Response::text("Plain text");

// Empty 204, and any status on top of any constructor
let empty = Response::no_content();
let created = Response::json(json!({"id": 1})).with_status(StatusCode::CREATED);

assert_eq!(json_resp.status(), StatusCode::OK);
assert_eq!(created.status(), StatusCode::CREATED);
```

## Extractors

Extractors are types that implement the `FromRequest` trait to extract data from requests.

### Available Extractors

- `Json<T>`: Extracts and deserializes JSON from request body
- `Query<T>`: Extracts and deserializes query parameters
- `Path<T>`: Extracts and deserializes path parameters
- `State<T>`: Extracts application state from request extensions
- `Form<T>`: Deserializes a URL-encoded form body
- `Cookies`: The request's cookies
- `RawBody<T>`: The body as `String`, `Bytes` or `Vec<u8>`

Your own type becomes an extractor by implementing `FromRequest`.

### Json Extractor

```rust
use toxi::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct CreateUser {
    name: String,
    email: String,
}

async fn create_user(Json(data): Json<CreateUser>) -> Result<Response> {
    Ok(Response::json(json!({
        "id": 1,
        "name": data.name,
        "email": data.email
    })))
}
```

### Query Extractor

```rust
use toxi::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Pagination {
    page: Option<u32>,
    limit: Option<u32>,
}

async fn list_items(Query(params): Query<Pagination>) -> Result<Response> {
    let page = params.page.unwrap_or(1);
    let limit = params.limit.unwrap_or(10);
    
    Ok(Response::json(json!({
        "page": page,
        "limit": limit
    })))
}
```

### Path Extractor

```rust
use toxi::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct UserId {
    id: u64,
}

async fn get_user(Path(params): Path<UserId>) -> Result<Response> {
    Ok(Response::json(json!({
        "id": params.id
    })))
}
```

### State Extractor

```rust
use toxi::prelude::*;
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    app_name: String,
}

async fn handler(State(state): State<Arc<AppState>>) -> Result<Response> {
    Ok(Response::json(json!({
        "app_name": state.app_name
    })))
}
```

## Application State

To share state across handlers, use the State extractor:

```rust,no_run
use toxi::prelude::*;
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    db_pool: DbPool,
    config: Config,
}

async fn handler(State(state): State<Arc<AppState>>) -> Result<Response> {
    // Use state.db_pool, state.config, etc.
    Ok(Response::text(format!("Hello from {}", state.config.app.name)))
}

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::load().map_err(|e| Error::InternalServerError(e.to_string()))?;
    let db_pool = DbPool::connect(&config.database.url).await.map_err(Error::internal)?;

    // Inject state into router
    let state = Arc::new(AppState { db_pool, config });

    let mut router = Router::new();
    router.with_state(state);
    router.get("/", handler);

    Server::new(router).listen(3000).await
}
```

`State<T>` looks the value up by its exact type, so the handler asks for
`State<Arc<AppState>>` because `Arc<AppState>` is what went in.

## Error Handling

Toxi uses a Result-based error handling system. `toxi::Result<T>` is
`std::result::Result<T, toxi::Error>`, and each `Error` variant answers
with its own status:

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

`serde_json`, `std::io`, `hyper` and `http` errors convert with `?` (a
JSON error is a 400, the rest are 500). For any other error,
`Error::internal(err)` makes a 500 and `Error::with_status(status, err)`
picks the status, both keeping the source error.

```rust
use toxi::prelude::*;

// In handlers
async fn handler(Query(q): Query<std::collections::HashMap<String, String>>) -> Result<Response> {
    let raw = q.get("count").ok_or_else(|| Error::BadRequest("count is required".into()))?;
    let count: u32 = raw
        .parse()
        .map_err(|_| Error::Validation(format!("{raw} is not a number")))?;

    Ok(Response::json(json!({ "count": count })))
}
```

## Server Configuration

The Server component listens on a socket and handles incoming connections:

```rust,no_run
use toxi::prelude::*;

async fn handler() -> Response {
    Response::text("Hello, World!")
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/", handler);

    Server::new(router)
        .listen("127.0.0.1:3000")
        .await
}
```

The server creates a new task for each incoming connection, enabling concurrent request handling.