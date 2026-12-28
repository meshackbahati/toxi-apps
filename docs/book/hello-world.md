# Hello World

Let's start with the classic "Hello, World!" example to get familiar with Toxi's basic concepts.

## The Simplest Application

Here's the most basic Toxi application:

```rust,no_run
use toxi::prelude::*;

async fn hello(_req: Request) -> Result<Response> {
    Ok(Response::text("Hello, World!"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Application::new(Config::load().unwrap_or_default());
    app.router_mut().get("/", hello);
    app.run().await
    // Alternative: Router::new(), router.get(...), Server::new(router).listen("127.0.0.1:3000")
}
```

Let's break this down:

1. `use toxi::prelude::*;`: Imports all the essential types and functions
2. `async fn hello(...)`: Defines a handler function that takes a request and returns a response
3. `_req: Request`: The incoming request (we use `_` since we don't use it)
4. `Ok(Response::text(...))`: Creates a text response
5. `Result<Response>`: The handler returns a Result with either a Response or an Error
6. `Application::new(Config::load().unwrap_or_default())`: Creates a new application instance from `toxi.toml` and the environment, or the defaults (`127.0.0.1:3000`) when there is neither
7. `app.router_mut().get("/", hello)`: Registers the hello function to handle GET requests to "/"
8. `.run().await`: Starts the server on the configured host and port

## Different Response Types

Let's explore different ways to respond:

### JSON Response
```rust
# use toxi::prelude::*;
use toxi::json_response;

async fn api_hello(_req: Request) -> Result<Response> {
    Ok(json_response!({
        "message": "Hello, World!",
        "timestamp": chrono::Utc::now().to_rfc3339()
    }))
}
```

### HTML Response
```rust
# use toxi::prelude::*;
async fn html_hello(_req: Request) -> Result<Response> {
    Ok(Response::html(r#"
        <!DOCTYPE html>
        <html>
        <head><title>Hello</title></head>
        <body>
            <h1>Hello, World!</h1>
            <p>Welcome to Toxi!</p>
        </body>
        </html>
    "#.to_string()))
}
```

### Different Routes
```rust,no_run
use toxi::prelude::*;

async fn home(_req: Request) -> Result<Response> {
    Ok(Response::text("Welcome to the home page!"))
}

async fn about(_req: Request) -> Result<Response> {
    Ok(Response::text("About us page"))
}

async fn contact(_req: Request) -> Result<Response> {
    Ok(Response::text("Contact information"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Application::new(Config::load().unwrap_or_default());
    
    app.router_mut().get("/", home);
    app.router_mut().get("/about", about);
    app.router_mut().get("/contact", contact);
    
    app.run().await
    // Alternative: Router::new(), router.get(...), Server::new(router).listen("127.0.0.1:3000")
}
```

## Using Path Parameters

Toxi supports path parameters that you can extract:

```rust,no_run
use toxi::prelude::*;
use toxi::json_response;

async fn greet(Path(name): Path<String>) -> Result<Response> {
    Ok(Response::text(format!("Hello, {}!", name)))
}

async fn user_details(Path(user_id): Path<u32>) -> Result<Response> {
    Ok(json_response!({
        "user_id": user_id,
        "name": format!("User {}", user_id),
        "active": true
    }))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Application::new(Config::load().unwrap_or_default());
    
    // Path parameter: /greet/Alice will extract "Alice"
    app.router_mut().get("/greet/:name", greet);
    
    // Numeric parameter: /users/123 will extract 123
    app.router_mut().get("/users/:user_id", user_details);
    
    app.run().await
    // Alternative: Router::new(), router.get(...), Server::new(router).listen("127.0.0.1:3000")
}
```

## Using Query Parameters

You can also extract query parameters:

```rust,no_run
use toxi::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct GreetingParams {
    name: Option<String>,
    title: Option<String>,
}

async fn personalized_greeting(Query(params): Query<GreetingParams>) -> Result<Response> {
    let name = params.name.unwrap_or_else(|| "World".to_string());
    let title = params.title.unwrap_or_else(|| "".to_string());
    
    let greeting = if title.is_empty() {
        format!("Hello, {}!", name)
    } else {
        format!("Hello, {} {}!", title, name)
    };
    
    Ok(Response::text(greeting))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Application::new(Config::load().unwrap_or_default());
    app.router_mut().get("/greet", personalized_greeting);
    
    app.run().await
    // Alternative: Router::new(), router.get(...), Server::new(router).listen("127.0.0.1:3000")
}

// This handles URLs like:
// /greet?name=Alice
// /greet?name=Bob&title=Mr.
```

## Using Request Body

For POST requests, you can extract JSON data:

```rust,no_run
use toxi::prelude::*;
use toxi::json_response;
use serde::Deserialize;

#[derive(Deserialize)]
struct CreateUser {
    name: String,
    email: String,
}

async fn create_user(Json(payload): Json<CreateUser>) -> Result<Response> {
    // Process the payload...
    Ok(json_response!({
        "message": "User created successfully",
        "user": {
            "id": 123, // In a real app, this would come from your database
            "name": payload.name,
            "email": payload.email
        }
    }))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Application::new(Config::load().unwrap_or_default());
    app.router_mut().post("/users", create_user);
    
    app.run().await
    // Alternative: Router::new(), router.post(...), Server::new(router).listen("127.0.0.1:3000")
}
```

## Error Handling

Let's add some error handling:

```rust,no_run
use toxi::prelude::*;

async fn maybe_error(query: Query<std::collections::HashMap<String, String>>) -> Result<Response> {
    // query values arrive as strings
    let should_error = query.0.get("error").map(|v| v == "true").unwrap_or(false);
    
    if should_error {
        return Err(Error::BadRequest("Something went wrong".to_string()));
    }
    
    Ok(Response::text("Success!"))
}

async fn not_found_handler(_req: Request) -> Result<Response> {
    Err(Error::NotFound("Nothing here".to_string()))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Application::new(Config::load().unwrap_or_default());
    
    app.router_mut().get("/maybe-error", maybe_error);
    app.router_mut().get("/not-found", not_found_handler);
    
    app.run().await
    // Alternative: Router::new(), router.get(...), Server::new(router).listen("127.0.0.1:3000")
}
```

## Complete Example with Multiple Features

Here's a more complete example combining multiple features:

```rust,no_run
use toxi::prelude::*;
use toxi::json_response;
use serde::{Serialize, Deserialize};

// not queried below, it shows the shape a model takes
#[derive(Model, sqlx::FromRow, Serialize, Deserialize)]
#[model(table = "users")]
pub struct User {
    id: i64,
    name: String,
}

#[derive(Deserialize)]
struct UserQuery {
    limit: Option<u32>,
    offset: Option<u32>,
}

async fn home(_req: Request) -> Result<Response> {
    Ok(Response::html(r#"
        <!DOCTYPE html>
        <html>
        <head><title>Toxi Demo</title></head>
        <body>
            <h1>Welcome to Toxi!</h1>
            <nav>
                <a href="/api/hello">API Hello</a> |
                <a href="/users?page=1">Users API</a> |
                <a href="/greet/World">Greet Route</a>
            </nav>
        </body>
        </html>
    "#.to_string()))
}

async fn api_hello(_req: Request) -> Result<Response> {
    Ok(json_response!({
        "message": "Hello from API",
        "framework": "Toxi",
        "version": "4.0"
    }))
}

async fn get_users(Query(params): Query<UserQuery>) -> Result<Response> {
    let limit = params.limit.unwrap_or(10);
    let offset = params.offset.unwrap_or(0);
    
    Ok(json_response!({
        "users": [
            {"id": 1, "name": "Alice", "email": "alice@example.com"},
            {"id": 2, "name": "Bob", "email": "bob@example.com"}
        ],
        "pagination": {
            "limit": limit,
            "offset": offset,
            "total": 2
        }
    }))
}

async fn greet_user(Path(name): Path<String>) -> Result<Response> {
    Ok(Response::text(format!("Hello, {}!", name)))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Application::new(Config::load().unwrap_or_default());
    
    app.router_mut().get("/", home);
    app.router_mut().get("/api/hello", api_hello);
    app.router_mut().get("/users", get_users);
    app.router_mut().get("/greet/:name", greet_user);
    
    app.run().await
    // Alternative: Router::new(), router.get(...), Server::new(router).listen("127.0.0.1:3000")
}
```

## Running Your Application

To run any of these examples:

1. Create a new Rust project: `cargo new hello-toxi`
2. Add Toxi to your `Cargo.toml`:
   ```toml
   [dependencies]
   toxi = { version = "4", default-features = false, features = ["database"] }
   tokio = { version = "1.0", features = ["full"] }
   serde = { version = "1.0", features = ["derive"] }
   serde_json = "1.0"
   chrono = { version = "0.4", features = ["serde"] }
   sqlx = { version = "0.8", default-features = false }
   ```

   `sqlx` is there for the model in the last example: its `FromRow` derive
   only resolves when sqlx is your own dependency.
3. Replace the contents of `src/main.rs` with your example
4. Run with `cargo run`
5. Visit `http://127.0.0.1:3000` in your browser

This Hello World example demonstrates the fundamental concepts of Toxi: handlers, routes, responses, and request data extraction. These concepts form the foundation for building more complex applications.