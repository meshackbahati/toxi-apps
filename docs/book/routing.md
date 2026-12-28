# Basic Routing

Routing is how your Toxi application maps HTTP requests to handler functions. This chapter covers the fundamentals of routing in Toxi.

## Basic Route Definitions

Routes in Toxi are defined by mapping HTTP methods and paths to handler functions:

```rust,no_run
use toxi::prelude::*;

// Define a handler function
async fn hello_world(_req: Request) -> Result<Response> {
    Ok(Response::text("Hello, World!"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    
    // Register a GET route at "/"
    router.get("/", hello_world);
    
    Server::new(router)
        .listen("127.0.0.1:3000")
        .await
}
```

## Supported HTTP Methods

Toxi supports all standard HTTP methods:

```rust,no_run
use toxi::prelude::*;

async fn handle_get(_req: Request) -> Result<Response> {
    Ok(Response::text("GET request handled"))
}

async fn handle_post(_req: Request) -> Result<Response> {
    Ok(Response::text("POST request handled"))
}

async fn handle_put(_req: Request) -> Result<Response> {
    Ok(Response::text("PUT request handled"))
}

async fn handle_delete(_req: Request) -> Result<Response> {
    Ok(Response::text("DELETE request handled"))
}

async fn handle_patch(_req: Request) -> Result<Response> {
    Ok(Response::text("PATCH request handled"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    
    router.get("/resource", handle_get);
    router.post("/resource", handle_post);
    router.put("/resource", handle_put);
    router.delete("/resource", handle_delete);
    router.patch("/resource", handle_patch);
    
    Server::new(router)
        .listen("127.0.0.1:3000")
        .await
}
```

## Path Parameters

Toxi supports path parameters that can be extracted using the `Path` extractor:

```rust,no_run
use toxi::prelude::*;
use toxi::json_response;

// Handler with path parameter
async fn get_user(Path(user_id): Path<u32>) -> Result<Response> {
    Ok(json_response!({
        "user_id": user_id,
        "name": format!("User {}", user_id),
        "email": format!("user{}@example.com", user_id)
    }))
}

// Handler with multiple path parameters
async fn get_user_post(Path((user_id, post_id)): Path<(u32, u32)>) -> Result<Response> {
    Ok(json_response!({
        "user_id": user_id,
        "post_id": post_id,
        "title": format!("Post {} by User {}", post_id, user_id)
    }))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    
    // Single parameter: /users/123
    router.get("/users/:user_id", get_user);
    
    // Multiple parameters: /users/123/posts/456
    router.get("/users/:user_id/posts/:post_id", get_user_post);
    
    Server::new(router)
        .listen("127.0.0.1:3000")
        .await
}
```

### Named Struct for Path Parameters

You can also use a named struct for better organization:

```rust
use toxi::prelude::*;
use toxi::json_response;
use serde::Deserialize;

#[derive(Deserialize)]
struct UserId {
    user_id: u32,
}

#[derive(Deserialize)]
struct UserPostId {
    user_id: u32,
    post_id: u32,
}

async fn get_user_by_struct(Path(params): Path<UserId>) -> Result<Response> {
    Ok(json_response!({
        "user_id": params.user_id,
        "name": format!("User {}", params.user_id)
    }))
}

async fn get_user_post_by_struct(Path(params): Path<UserPostId>) -> Result<Response> {
    Ok(json_response!({
        "user_id": params.user_id,
        "post_id": params.post_id,
        "title": format!("Post {} by User {}", params.post_id, params.user_id)
    }))
}

let mut router = Router::new();
router.get("/users/:user_id", get_user_by_struct);
router.get("/users/:user_id/posts/:post_id", get_user_post_by_struct);
```

The struct's field names have to match the `:names` in the pattern.

## Query Parameters

Query parameters can be extracted using the `Query` extractor:

```rust,no_run
use toxi::prelude::*;
use toxi::json_response;
use serde::Deserialize;

#[derive(Deserialize)]
struct UserQuery {
    page: Option<u32>,
    limit: Option<u32>,
    sort: Option<String>,
    active: Option<bool>,
}

async fn get_users(Query(params): Query<UserQuery>) -> Result<Response> {
    let page = params.page.unwrap_or(1);
    let limit = params.limit.unwrap_or(10);
    let sort = params.sort.unwrap_or_else(|| "id".to_string());
    let active = params.active.unwrap_or(true);
    
    Ok(json_response!({
        "users": [], // In a real app, this would come from your database
        "pagination": {
            "page": page,
            "limit": limit,
            "total": 100 // In a real app, this would be the actual count
        },
        "filters": {
            "sort": sort,
            "active": active
        }
    }))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    
    // Handles: /users?page=2&limit=20&sort=name&active=true
    router.get("/users", get_users);
    
    Server::new(router)
        .listen("127.0.0.1:3000")
        .await
}
```

## Route Groups and Nesting

There is no `nest` or `group` method: a group is a shared prefix in the
patterns you register. You can group related routes for better organization:

```rust,no_run
use toxi::prelude::*;
use toxi::json_response;

// API versioning example
async fn v1_users(_req: Request) -> Result<Response> {
    Ok(json_response!({ "version": "1", "endpoint": "users" }))
}

async fn v2_users(_req: Request) -> Result<Response> {
    Ok(json_response!({ "version": "2", "endpoint": "users", "enhanced": true }))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    
    // Versioned APIs
    router.get("/api/v1/users", v1_users);
    router.get("/api/v2/users", v2_users);
    
    Server::new(router)
        .listen("127.0.0.1:3000")
        .await
}
```

## Wildcard Routes

Toxi supports wildcard routes for catch-all functionality:

```rust,no_run
use toxi::prelude::*;

async fn catch_all(_req: Request) -> Result<Response> {
    Ok(Response::text("Page not found".to_string()))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    
    router.get("/", || async { Response::text("Home page") });
    router.get("/about", || async { Response::text("About page") });

    // Catches any GET not matched by a more specific route,
    // whatever order they were registered in
    router.get("/*rest", catch_all);
    
    Server::new(router)
        .listen("127.0.0.1:3000")
        .await
}
```

## Route Middleware

`Router::layer` wraps every route registered *after* it, so routes added
before the call stay unwrapped. The layer's service has to be an
`Endpoint`, which is a handler after extraction: it takes the request and
returns a boxed future of `Result<Response>`.

```rust,no_run
use std::future::Future;
use std::pin::Pin;
use toxi::prelude::*;
use toxi::router::Endpoint;

struct Logging<E>(E);

impl<E: Endpoint> Endpoint for Logging<E> {
    fn call(&self, req: Request) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>> {
        println!("Request: {} {}", req.method(), req.uri());
        let next = self.0.call(req);
        Box::pin(async move {
            let response = next.await?;
            println!("Response: {}", response.status());
            Ok(response)
        })
    }
}

struct LoggingLayer;

impl<E> tower::Layer<E> for LoggingLayer {
    type Service = Logging<E>;
    fn layer(&self, inner: E) -> Self::Service {
        Logging(inner)
    }
}

async fn public_route() -> Response {
    Response::text("Anyone can see this")
}

async fn protected_route(_req: Request) -> Result<Response> {
    Ok(Response::text("This is a protected route"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/", public_route);

    // Apply middleware to the routes registered from here on
    let mut router = router.layer(LoggingLayer);
    router.get("/protected", protected_route);

    Server::new(router)
        .listen("127.0.0.1:3000")
        .await
}
```

Middleware for the whole application goes around the router with
`ServiceBuilder` instead; see [Middleware](./middleware.md).

## Route Organization Best Practices

### 1. Order Does Not Matter
A literal segment always beats a `:param`, and a `:param` beats a `*`,
so both of these orders route `/users/list` to `list_users`:

```rust
# use toxi::prelude::*;
# async fn get_user() -> Response { Response::text("one") }
# async fn list_users() -> Response { Response::text("all") }
# let mut router = Router::new();
router.get("/users/:id", get_user);
router.get("/users/list", list_users); // still reached

// the same table, the other way round
router.get("/users/list", list_users);
router.get("/users/:id", get_user);
```

Registering the same method and path twice keeps the last one.

### 2. Group Related Routes
Keep related functionality together:

```rust
# use toxi::prelude::*;
# async fn get_users() -> Response { Response::ok() }
# async fn create_user() -> Response { Response::ok() }
# async fn get_user() -> Response { Response::ok() }
# async fn update_user() -> Response { Response::ok() }
# async fn delete_user() -> Response { Response::ok() }
# async fn get_posts() -> Response { Response::ok() }
# async fn create_post() -> Response { Response::ok() }
# async fn get_post() -> Response { Response::ok() }
# let mut router = Router::new();
// Group user-related routes
router.get("/users", get_users);
router.post("/users", create_user);
router.get("/users/:id", get_user);
router.put("/users/:id", update_user);
router.delete("/users/:id", delete_user);

// Group post-related routes
router.get("/posts", get_posts);
router.post("/posts", create_post);
router.get("/posts/:id", get_post);
```

### 3. Use Descriptive Names
Make your route patterns descriptive and consistent:

```text
// Good: clear and RESTful
"/users/:user_id/posts/:post_id/comments"
"/api/v1/users/search"
"/admin/dashboard/stats"

// Less ideal: unclear or inconsistent
"/u/:id/p/:pid/c"
"/search/v1/user"
"/dashboard/admin/stats"
```

## Summary

Routing in Toxi is straightforward and flexible:

- Use `.get()`, `.post()`, `.put()`, `.delete()`, etc. to register routes
- Extract path parameters with `Path<T>`
- Extract query parameters with `Query<T>`
- Organize routes logically and consistently
- Specific routes win over `:param` and wildcard routes in any order
- Apply middleware to a set of routes with `Router::layer`, or to everything with `ServiceBuilder`

With these routing fundamentals, you can create well-structured applications that handle various types of requests effectively.