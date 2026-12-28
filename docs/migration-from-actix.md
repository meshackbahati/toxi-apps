# Migrating from Actix-web to Toxi

## Crate Comparison

| Actix-web | Toxi |
|-----------|------|
| `actix-web` | `toxi` |
| `actix-rt` | `tokio` |
| `actix-tera` | Built-in `TemplateContext` |
| `actix-cors` | `Server::with_cors(CorsConfig)` |

## Application State

```rust,ignore
// Actix-web code, shown for comparison.
use actix_web::web;

struct AppState { db: sqlx::Pool<Sqlite> }

async fn handler(data: web::Data<AppState>) -> impl Responder {
    let _ = data.db.clone();
    HttpResponse::Ok().finish()
}
```

```rust
// Toxi
use std::sync::Arc;
use toxi::{Response, State};

struct AppState { db: sqlx::Pool<sqlx::Sqlite> }

async fn handler(State(state): State<Arc<AppState>>) -> Response {
    let _ = state.db.clone();
    Response::text("ok")
}
```

Register the state once with `router.with_state(Arc::new(AppState { .. }))`. `State<T>` needs `T: Clone`, which an `Arc` gives you.

## Routes & Handlers

```rust,ignore
// Actix-web code, shown for comparison.
App::new()
    .route("/users/{id}", web::get().to(get_user))
    .route("/users", web::post().to(create_user))
```

```rust
// Toxi
use toxi::{Path, Response, Result, Router};

async fn get_user(Path(id): Path<u64>) -> Result<Response> {
    Ok(Response::text(format!("user {id}")))
}

async fn create_user() -> Result<Response> {
    Ok(Response::text("created"))
}

let mut router = Router::new();
router.get("/users/:id", get_user);
router.post("/users", create_user);
```

## Extractors

| Purpose | Actix-web | Toxi |
|---------|-----------|------|
| JSON body | `web::Json<T>` | `Json<T>` |
| Path params | `web::Path<T>` | `Path<T>` |
| Query string | `web::Query<T>` | `Query<T>` |
| Headers | `HttpRequest` + `.headers()` | take `Request` and call `.headers()`, or write a `FromRequest` extractor |

A handler takes either extractors or the raw `Request`, not both.

## Middleware

```rust,ignore
// Actix-web code, shown for comparison.
App::new()
    .wrap(Logger::default())
    .wrap_fn(|req, srv| srv.call(req).map(|res| res))
```

```rust
// Toxi, Tower layers around the router; CORS goes on the server
use toxi::{CorsConfig, Request, Response, Result, Router, Server};
use toxi::middleware::{LoggerLayer, RequestIdLayer, ServiceBuilder};

async fn index(_req: Request) -> Result<Response> {
    Ok(Response::text("hi"))
}

let mut router = Router::new();
router.get("/", index);

let app = ServiceBuilder::new()
    .layer(RequestIdLayer::new())
    .layer(LoggerLayer)
    .service(router);

let server = Server::new(app).with_cors(CorsConfig::permissive());
```

Per-route middleware that only needs the request goes on the router with `Router::layer`, as a `tower::Layer` whose service implements `toxi::router::Endpoint`.

## Template Rendering

```rust,ignore
// Actix-web code, shown for comparison.
async fn index(tmpl: web::Data<Tera>) -> impl Responder {
    let ctx = tera::Context::new();
    tmpl.render("index.html", &ctx).unwrap()
}
```

```rust
// Toxi
use toxi::{AnyResult, Response, State};
use toxi::template::{Context, TemplateContext};

// router.with_state(TemplateContext::new("templates"));
async fn index(State(templates): State<TemplateContext>) -> AnyResult<Response> {
    let mut ctx = Context::new();
    ctx.set("name", "world");
    Ok(Response::html(templates.render("index.html", &ctx)?))
}
```

## Database

```rust,ignore
// Actix-web code, shown for comparison.
async fn handler(pool: web::Data<sqlx::Pool<Sqlite>>) -> impl Responder {
    sqlx::query("SELECT 1").fetch_one(pool.get_ref()).await;
}
```

```rust
// Toxi
use toxi::{Response, State};
use toxi::db::DbPool;

// DbPool is cheap to clone, so it can be the state directly
async fn handler(State(pool): State<DbPool>) -> Response {
    let _ = sqlx::query("SELECT 1").fetch_one(pool.pool()).await;
    Response::text("ok")
}
```

## Request/Response

| Concept | Actix-web | Toxi |
|---------|-----------|------|
| Request | `HttpRequest` | `toxi::Request` (an `http::Request`) |
| Response | `HttpResponse` | `toxi::Response`, which wraps and derefs to `http::Response<Body>` |
| Error | `actix_web::Error` | `toxi::Error` |
| JSON return | `HttpResponse::Ok().json(&val)` | `Response::json(val)` |

## Key Notes

- Actix-web uses a trait-object-based middleware system; Toxi uses Tower's layer system (more composable).
- Toxi does not require `actix-rt`: just `#[tokio::main]`.
- Route param syntax: `{id}` (Actix) vs `:id` (Toxi).
- Toxi handlers return `Response` or `Result<Response, E>` for any `E: Into<toxi::Error>`; `AnyResult<Response>` accepts any error type.
