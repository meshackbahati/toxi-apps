# Migrating from Rocket to Toxi

## Crate Comparison

| Rocket | Toxi |
|--------|------|
| `rocket` | `toxi` |
| `rocket_dyn_templates` | Built-in `TemplateContext` |
| `rocket::fairing` | Tower middleware layers |
| `rocket::serde::json::Json` | `toxi::extract::Json` |

## Routing

```rust,ignore
// Rocket code, shown for comparison.
#[get("/users/<id>")]
fn get_user(id: u64) -> Json<User> { ... }

#[post("/users", data = "<user>")]
fn create_user(user: Json<NewUser>) -> Json<User> { ... }
```

```rust
// Toxi, one registration call per route
use toxi::{Json, Path, Response, Result, Router};

#[derive(serde::Deserialize)]
struct NewUser { name: String }

async fn get_user(Path(id): Path<u64>) -> Result<Response> {
    Ok(Response::json(serde_json::json!({ "id": id })))
}

async fn create_user(Json(user): Json<NewUser>) -> Result<Response> {
    Ok(Response::json(serde_json::json!({ "name": user.name })))
}

let mut router = Router::new();
router.get("/users/:id", get_user);
router.post("/users", create_user);
```

## State

```rust,ignore
// Rocket code, shown for comparison.
use std::sync::Arc;

struct AppState { pool: sqlx::PgPool }

#[get("/")]
fn index(state: &State<Arc<AppState>>) -> String {
    format!("Pool: {}", state.pool)
}
```

```rust
// Toxi
use std::sync::Arc;
use toxi::{Response, Router, State};

struct AppState { pool: toxi::db::DbPool }

async fn index(State(state): State<Arc<AppState>>) -> Response {
    Response::text(format!("Pool: {:?}", state.pool))
}

// register once: router.with_state(Arc::new(AppState { pool }))
let mut router = Router::new();
router.get("/", index);
```

## Data Extractors

```rust,ignore
// Rocket code, shown for comparison.
#[post("/form")]
fn submit(form: Form<FormData>) -> String { ... }

#[post("/json")]
fn submit_json(data: Json<Payload>) -> String { ... }
```

```rust
// Toxi
use toxi::{Form, Json, Response, Router};

#[derive(serde::Deserialize)]
struct FormData { name: String }

#[derive(serde::Deserialize)]
struct Payload { name: String }

let mut router = Router::new();
router.post("/form", |Form(form): Form<FormData>| async move { Response::text(form.name) });
router.post("/json", |Json(data): Json<Payload>| async move { Response::text(data.name) });
```

## Templates

```rust,ignore
// Rocket code, shown for comparison.
use rocket_dyn_templates::{Template, context};

#[get("/")]
fn index() -> Template {
    Template::render("index", context! { name: "world" })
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

## Error Handling / Catchers

```rust,ignore
// Rocket code, shown for comparison.
#[catch(404)]
fn not_found() -> String {
    "Resource not found".to_string()
}

rocket::build().register("/", catchers![not_found])
```

```rust
// Toxi, early return with framework errors
use toxi::Response;

async fn handler() -> Result<Response, toxi::Error> {
    Err(toxi::Error::NotFound("Resource not found".into()))
}
```

A path with no route is answered 404 by the router, and every error response is JSON: `{"error": "<message>"}`.

## Fairings to Middleware

```rust,ignore
// Rocket code, shown for comparison.
struct Logger;
#[rocket::async_trait]
impl Fairing for Logger {
    fn info(&self) -> Info { Info { name: "Logger", kind: Kind::Request } }
    async fn on_request(&self, req: &mut Request<'_>, _: &mut Data<'_>) { }
}
```

```rust
// Toxi, a Tower layer around the router
use toxi::{Response, Router};
use toxi::middleware::{LoggerLayer, ServiceBuilder};

async fn handler() -> Response {
    Response::text("hi")
}

let mut router = Router::new();
router.get("/", handler);

let app = ServiceBuilder::new().layer(LoggerLayer).service(router);
```

## Launch

```rust,ignore
// Rocket code, shown for comparison.
#[rocket::main]
async fn main() {
    rocket::build().mount("/", routes![index]).launch().await;
}
```

```rust,no_run
// Toxi
use toxi::{Response, Router, Server};

async fn index() -> Response {
    Response::text("hello")
}

#[tokio::main]
async fn main() {
    let mut router = Router::new();
    router.get("/", index);
    Server::new(router).listen("0.0.0.0:3000").await.unwrap();
}
```

## Key Differences

| Rocket | Toxi |
|--------|------|
| Attribute-based routing (`#[get]`, `#[post]`) | Registration calls (`router.get()`, `router.post()`) |
| `&State<T>` | `State<Arc<T>>` |
| `#[catch]` for error handling | `Error::NotFound`, `Error::BadRequest` etc. |
| Fairings system | Tower middleware (Layered) |
| `#[launch]` / `#[rocket::main]` | `#[tokio::main]` |
| `context!` macro for templates | `Context::new()` and `ctx.set("key", value)` |
| Managed pool via Rocket state | `DbPool` wrapper or raw sqlx |

## Notes

- Rocket uses `<id>` in routes; Toxi uses `:id`.
- Toxi handlers must be `async fn`; Rocket supports sync handlers.
- Rocket's form/query/JSON extractors map directly to Toxi equivalents.
- No need for Rocket's `build` / `launch` ceremony, just `Server::new(router).listen(addr)`.
