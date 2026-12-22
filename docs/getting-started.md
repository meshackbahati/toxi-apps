# Getting Started with Toxi

This guide will walk you through creating your first Toxi application.

## Prerequisites

Before you begin, ensure you have:

- Rust 1.75 or higher
- Cargo package manager
- Git (for project templates)

## Installation

### Install the Toxi CLI

The easiest way to start is by installing the Toxi CLI tool:

```bash
# Install from crates.io
cargo install toxi-cli

# Or install from a local checkout of the repository
cargo install --path toxi-cli
```

The installed executable is `toxi`.

### Create a New Project

Use the CLI to create a new project:

```bash
toxi new my-awesome-app
cd my-awesome-app
```

This creates a project with the following structure:

```
my-awesome-app/
├── Cargo.toml
├── README.md
├── toxi.toml
├── migrations/
├── seeds/
├── src/
│   ├── main.rs
│   ├── controllers/
│   ├── events/
│   ├── jobs/
│   ├── middleware/
│   ├── models/
│   ├── policies/
│   ├── routes/
│   ├── services/
│   └── validators/
├── templates/
├── public/
└── tests/
```

## Basic Application Structure

Let's look at the main application file (`src/main.rs`):

```rust
use toxi::prelude::*;

async fn hello_world(_req: Request) -> Result<Response> {
    Ok(Response::text("Hello, Toxi!"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Router::new();
    
    app.get("/", hello_world);
    
    Server::new(app)
        .listen("127.0.0.1:3000".parse().unwrap())
        .await
}
```

### Running Your Application

```bash
# Start the development server
toxi dev

# Override the app port
toxi dev --port 8080

# Or build and run normally
cargo run
```

## Routing Basics

Toxi provides flexible routing with support for different HTTP methods and path parameters.

### Basic Routes

```rust
use toxi::prelude::*;

let mut router = Router::new();

// Different HTTP methods
router.get("/users", list_users);
router.post("/users", create_user);
router.put("/users/:id", update_user);
router.delete("/users/:id", delete_user);
```

### Path Parameters

Routes can include parameters using the `:name` syntax:

```rust
// This route captures the user ID
router.get("/users/:id", get_user);

// Multiple parameters
router.get("/users/:user_id/posts/:post_id", get_post);

// Wildcards (matches any path after /files/)
router.get("/files/*", serve_file);
```

## Request Handling

Handlers are async functions that receive a `Request` (alias for `ToxiRequest`) and return a `Result<Response>` (alias for `ToxiResponse`).

### Simple Handler

```rust
use toxi::prelude::*;

async fn simple_handler(_req: Request) -> Result<Response> {
    Ok(Response::text("Hello from a handler!"))
}
```

### Handler with JSON Response

```rust
use toxi::prelude::*;

async fn api_handler(_req: Request) -> Result<Response> {
    let data = json!({
        "message": "Hello from API",
        "status": "success"
    });
    
    Ok(Response::json(data))
}
```

## Using Extractors

Extractors make it easy to extract data from requests in a type-safe way.

### JSON Extractor

```rust
use toxi::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct CreateUserRequest {
    name: String,
    email: String,
}

async fn create_user(Json(payload): Json<CreateUserRequest>) -> Result<Response> {
    // payload contains the deserialized JSON data
    let user = json!({
        "id": 1,
        "name": payload.name,
        "email": payload.email
    });
    
    Ok(Response::json(user))
}
```

### Query Parameters Extractor

```rust
use toxi::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct ListQuery {
    page: Option<u32>,
    limit: Option<u32>,
}

async fn list_items(Query(params): Query<ListQuery>) -> Result<Response> {
    let page = params.page.unwrap_or(1);
    let limit = params.limit.unwrap_or(10);
    
    Ok(json_response!({
        "page": page,
        "limit": limit,
        "items": []
    }))
}
```

### Path Parameters Extractor

```rust
use toxi::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct UserId {
    id: u64,
}

async fn get_user(Path(params): Path<UserId>) -> Result<Response> {
    Ok(json_response!({
        "id": params.id,
        "name": "User Name"
    }))
}
```

## Database Integration

To use the database features, enable the database feature in your `Cargo.toml`:

```toml
[dependencies]
toxi = { version = "4", features = ["database"] }
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
```

### Define a Model

```rust
use toxi::prelude::*;
use toxi::db::{Model, Database};
use serde::{Deserialize, Serialize};

#[derive(Model, Serialize, Deserialize, Clone)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,  // Enables soft deletes
}
```

### Database Operations

```rust
use toxi::prelude::*;
use toxi::db::Database;

// Create a user
async fn create_user_handler(
    db: &impl Database,
    name: String,
    email: String
) -> Result<User> {
    let mut user = User {
        id: 0,
        name,
        email,
        created_at: chrono::Utc::now().timestamp(),
        updated_at: chrono::Utc::now().timestamp(),
        deleted_at: None,
    };
    
    user.create(db).await?;
    Ok(user)
}

// Find a user by ID
async fn find_user_handler(db: &impl Database, id: i64) -> Result<Option<User>> {
    User::find(db, id).await
}

// Get all users
async fn all_users_handler(db: &impl Database) -> Result<Vec<User>> {
    User::all(db).await
}
```

## Adding Middleware

Toxi integrates with the `tower` ecosystem for middleware. Use `ServiceBuilder` to compose middleware:

```rust
use toxi::prelude::*;
use toxi_middleware::{ServiceBuilder, LoggerLayer, CorsLayer};

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/", handler);
    
    // Add middleware
    let service = ServiceBuilder::new()
        .layer(LoggerLayer)              // Log requests/responses
        .layer(CorsLayer::permissive()) // Allow cross-origin requests
        .service(router);
    
    Server::new(service)
        .listen("127.0.0.1:3000".parse().unwrap())
        .await
}
```

## Complete Example: User API

Here's a complete example of a user management API:

```rust
use toxi::prelude::*;
use toxi::db::{Model, Database, DbPool};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Model, Serialize, Deserialize, Clone)]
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
}

#[derive(Deserialize)]
struct CreateUserRequest {
    name: String,
    email: String,
}

#[derive(Deserialize)]
struct UserIdParam {
    id: i64,
}

async fn create_user(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateUserRequest>
) -> Result<Response> {
    let mut user = User {
        id: 0,
        name: payload.name,
        email: payload.email,
        created_at: chrono::Utc::now().timestamp(),
        updated_at: chrono::Utc::now().timestamp(),
    };
    
    user.create(&state.db).await
        .map_err(|e| Error::Server(format!("Database error: {}", e)))?;
    
    Ok(json_response!(user))
}

async fn get_user(
    State(state): State<Arc<AppState>>,
    Path(params): Path<UserIdParam>
) -> Result<Response> {
    match User::find(&state.db, params.id).await {
        Ok(Some(user)) => Ok(json_response!(user)),
        Ok(None) => Err(Error::NotFound),
        Err(e) => Err(Error::Server(format!("Database error: {}", e))),
    }
}

async fn list_users(
    State(state): State<Arc<AppState>>
) -> Result<Response> {
    let users = User::all(&state.db).await
        .map_err(|e| Error::Server(format!("Database error: {}", e)))?;
    
    Ok(json_response!({
        "users": users,
        "total": users.len()
    }))
}

async fn update_user(
    State(state): State<Arc<AppState>>,
    Path(params): Path<UserIdParam>,
    Json(payload): Json<CreateUserRequest>
) -> Result<Response> {
    let mut user = match User::find(&state.db, params.id).await {
        Ok(Some(u)) => u,
        Ok(None) => return Err(Error::NotFound),
        Err(e) => return Err(Error::Server(format!("Database error: {}", e))),
    };
    
    user.name = payload.name;
    user.email = payload.email;
    user.updated_at = chrono::Utc::now().timestamp();
    
    user.update(&state.db).await
        .map_err(|e| Error::Server(format!("Database error: {}", e)))?;
    
    Ok(json_response!(user))
}

async fn delete_user(
    State(state): State<Arc<AppState>>,
    Path(params): Path<UserIdParam>
) -> Result<Response> {
    let user = match User::find(&state.db, params.id).await {
        Ok(Some(u)) => u,
        Ok(None) => return Err(Error::NotFound),
        Err(e) => return Err(Error::Server(format!("Database error: {}", e))),
    };
    
    user.delete(&state.db).await
        .map_err(|e| Error::Server(format!("Database error: {}", e)))?;
    
    Ok(json_response!({ "message": "User deleted" }))
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize database
    let db = DbPool::connect("sqlite::memory:").await?;
    
    // Prepare application state
    let state = Arc::new(AppState { db });
    
    // Create router with routes
    let mut router = Router::new();
    router.get("/users", list_users);
    router.post("/users", create_user);
    router.get("/users/:id", get_user);
    router.put("/users/:id", update_user);
    router.delete("/users/:id", delete_user);
    
    // Inject state into router
    let router = router.with_state(state);
    
    // Add middleware
    let service = ServiceBuilder::new()
        .layer(LoggerLayer)
        .service(router);
    
    println!("User API server starting on http://127.0.0.1:3000");
    println!("Available endpoints:");
    println!("   GET    /users          - List all users");
    println!("   POST   /users          - Create a new user");
    println!("   GET    /users/:id      - Get user by ID");
    println!("   PUT    /users/:id      - Update user");
    println!("   DELETE /users/:id      - Delete user");
    
    Server::new(service)
        .listen("127.0.0.1:3000".parse().unwrap())
        .await
}
```

## Testing Your Application

To run tests:

```bash
# Run all tests
cargo test

# Run tests with specific features
cargo test --features database

# Run tests with output
cargo test -- --nocapture
```

## Development Workflow

A typical development workflow:

1. **Create project**: `toxi new my-app`
2. **Generate code**: `toxi generate model User` or `toxi generate controller UserController`
3. **Create migrations**: `toxi migrate create create_users_table`
4. **Run migrations**: `toxi migrate`
5. **Start development server**: `toxi dev`
6. **Iterate on code**

## Next Steps

- [Database Guide](database.md) - Learn more about the ORM
- [Authentication Guide](authentication.md) - Add user authentication
- [Templating Guide](templating.md) - Server-side rendering
- [Middleware Guide](middleware.md) - Add functionality with middleware
- [API Reference](api-reference.md) - Complete API documentation
- [Advanced Features](advanced-features.md) - Explore advanced functionality
