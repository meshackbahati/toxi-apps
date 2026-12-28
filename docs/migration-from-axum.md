# Migrating from Axum to Toxi

## Crate Comparison

| Axum | Toxi |
|------|------|
| `axum` | `toxi` |
| `axum::Router` | `toxi::Router` |
| `axum::extract::*` | `toxi::extract::*` |
| `axum::response::*` | `toxi::Response` and its constructors |
| No built-in templates | `toxi::template::TemplateContext` |
| No built-in auth | `toxi::auth` |
| No built-in ORM | `toxi::db` ORM & `DbPool` |

**Migration from Axum is the easiest, Toxi's API is directly inspired by Axum.**

## Router

```rust,ignore
// Axum code, shown for comparison.
use axum::{Router, routing::get};

Router::new()
    .route("/", get(handler))
    .route("/users/:id", get(get_user))
```

```rust
// Toxi: one method per HTTP verb, on a mutable router
use toxi::{Path, Response, Result, Router};

async fn handler() -> Result<Response> {
    Ok(Response::text("home"))
}

async fn get_user(Path(id): Path<u64>) -> Result<Response> {
    Ok(Response::text(id.to_string()))
}

let mut router = Router::new();
router.get("/", handler);
router.get("/users/:id", get_user);
```

## Extractors

```rust,ignore
// Axum code, shown for comparison.
use axum::extract::{Path, Query, Json, State};
use std::sync::Arc;

async fn handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<u64>,
    Query(params): Query<HashMap<String, String>>,
    Json(body): Json<Payload>,
) -> Json<Value> {
    Json(json!({ "id": id }))
}
```

```rust
// Toxi: the same extractor names; the handler returns a Response
use std::collections::HashMap;
use std::sync::Arc;
use toxi::extract::{Json, Path, Query, State};
use toxi::{Response, Result};

struct AppState;

#[derive(serde::Deserialize)]
struct Payload {}

async fn handler(
    State(_state): State<Arc<AppState>>,
    Path(id): Path<u64>,
    Query(_params): Query<HashMap<String, String>>,
    Json(_body): Json<Payload>,
) -> Result<Response> {
    Ok(Response::json(serde_json::json!({ "id": id })))
}
```

Extractors run in the order declared, and only one may read the body. A handler takes either extractors or the raw `Request`, not both.

## State

Both use `State<Arc<AppState>>`. In Toxi the state is registered on the router with `router.with_state(value)`, one value per type, and `State<T>` needs `T: Clone`.

```rust,ignore
// Axum code, shown for comparison.
use axum::extract::State;
```

```rust
// Toxi
use toxi::extract::State;
```

## Middleware

Toxi stacks Tower layers with `ServiceBuilder` around the router. Layers built for plain `http` services that change the response body type, such as tower-http's `CorsLayer` and `TraceLayer`, do not apply to a Toxi router; use Toxi's own layers and `Server::with_cors`.

```rust,ignore
// Axum code, shown for comparison.
use tower::ServiceBuilder;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

let app = Router::new().layer(ServiceBuilder::new()
    .layer(CorsLayer::permissive())
    .layer(TraceLayer::new_for_http()));
```

```rust
// Toxi
use toxi::{CorsConfig, Response, Result, Router, Server};
use toxi::middleware::{LoggerLayer, RequestIdLayer, ServiceBuilder};

async fn index() -> Result<Response> {
    Ok(Response::text("hi"))
}

let mut router = Router::new();
router.get("/", index);

let app = ServiceBuilder::new()
    .layer(RequestIdLayer::new())
    .layer(LoggerLayer) // one log line per request
    .service(router);

let server = Server::new(app).with_cors(CorsConfig::permissive());
```

## Templates (New in Toxi)

Axum has no built-in templating; you add a crate such as minijinja, tera or handlebars. Toxi ships one:

```rust
use toxi::{AnyResult, Response, State};
use toxi::template::{Context, TemplateContext};

// router.with_state(TemplateContext::new("templates"));
async fn index(State(templates): State<TemplateContext>) -> AnyResult<Response> {
    let mut ctx = Context::new();
    ctx.set("title", "Home");
    Ok(Response::html(templates.render("index.html", &ctx)?))
}
```

## Database (New in Toxi)

```rust,ignore
// Axum code, shown for comparison.
use sqlx::PgPool;

let pool = PgPool::connect("...").await.unwrap();
let app = Router::new().with_state(Arc::new(AppState { pool }));
```

```rust,no_run
// Toxi, built-in DbPool with ORM support
use toxi::db::DbPool;
use toxi::{Response, Result, Router, State};

async fn handler(State(_pool): State<DbPool>) -> Result<Response> {
    Ok(Response::text("ok"))
}

# #[tokio::main]
# async fn main() {
let pool = DbPool::connect("sqlite://db.sqlite").await.unwrap();
let mut router = Router::new();
router.with_state(pool); // DbPool is Clone, so it can be the state directly
router.get("/", handler);
# }
```

## Response Types

| Axum | Toxi |
|------|------|
| `impl IntoResponse` | `Response`, or `Result<Response, E>` |
| `Json(val)` | `Response::json(val)` |
| `Html(val)` | `Response::html(val)` |
| `StatusCode` | `Response::no_content()`, or `.with_status(StatusCode)` on any response |
| `(StatusCode, Json<T>)` | `Response::json(val).with_status(StatusCode)` |
| `Response` | `Response` (both built on `http::Response`) |

## What You Gain

| Feature | Axum | Toxi |
|---------|------|------|
| Templating | External crate | Built-in `TemplateContext` |
| Auth / JWT | External crate | Built-in `toxi::auth` |
| ORM / Migrations | External crate | Built-in `toxi::db` with derive macros |
| CLI scaffolding | None | `toxi new` (from `toxi-cli`) |
| Config (TOML) | Manual | `toxi.toml` read by `Config::load()` |

## Migration Steps

1. Replace `axum::` imports with `toxi::` (e.g. `axum::Router` to `toxi::Router`).
2. Change `Router::new().route("/", get(f))` to `router.get("/", f)` on a `let mut router = Router::new();`.
3. Make handlers return `Response` or `Result<Response>`, using `Response::json`, `Response::html` and `.with_status`.
4. Wrap application state in `Arc` if not already done, and register it with `router.with_state`.
5. Optionally adopt `DbPool` instead of raw sqlx pool.
6. Add templates or auth using Toxi's built-in modules.
