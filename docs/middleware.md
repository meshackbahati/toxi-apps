# Middleware

Toxi provides a middleware system built on top of the `tower` ecosystem, allowing you to intercept and modify requests and responses.

## Overview

Middleware in Toxi allows you to:

- Log requests and responses
- Handle cross-origin resource sharing (CORS)
- Implement security headers
- Add request IDs for tracing
- Implement rate limiting
- Handle authentication
- Add compression
- Implement timeouts

## Installation

Middleware components are included with the core framework, as
`toxi::middleware`:

```toml
[dependencies]
toxi = "4.0"
```

`toxi-middleware` has two features, both on by default in the crate:
`db-rate-limit` (`RateLimiter::with_db`) and `tower-http-full` (every
tower-http layer, plus the `CompressionLayer` re-export). Through the `toxi`
facade, `tower-http-full` is its own feature and is part of `full`.

## Middleware Layers

### Router-Level vs Service-Level Middleware

Toxi supports two levels of middleware:

**Router-Level Middleware** (applied via `router.layer()`):
- A `tower::Layer<EndpointService>` whose service implements Toxi's
  `Endpoint` trait (request in, `Result<Response>` out)
- Applies to the routes registered after it
- Examples: custom auth checks for one router

**Service-Level Middleware** (applied via `ServiceBuilder`):
- Any `tower::Service` over Toxi's `Request` and `Response`, with
  `toxi::Error` as the error type
- Applied to the entire service chain, not just the router
- **Recommended approach** for most use cases, and where every built-in
  layer goes

> **Important**: tower-http's `CorsLayer` and `CompressionLayer` (re-exported from `toxi::middleware`) change the response body type, so they work on plain `http` services but cannot wrap a Toxi `Router` at either level. Use `Server::with_cors` for CORS and `CompressLayer` for compression.

### Using ServiceBuilder (Recommended)

The recommended way to add middleware is using `ServiceBuilder`:

```rust,no_run
use toxi::prelude::*;
use toxi::middleware::{CompressLayer, LoggerLayer, ServiceBuilder};

async fn handler(_req: Request) -> Result<Response> {
    Ok(Response::text("hello"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/", handler);

    // Compose middleware using ServiceBuilder
    let service = ServiceBuilder::new()
        .layer(LoggerLayer)             // Log requests/responses
        .layer(CompressLayer::new())    // Compress responses
        .service(router);

    Server::new(service)
        .with_cors(CorsConfig::permissive()) // Allow cross-origin requests
        .listen("127.0.0.1:3000")
        .await
}
```

## Built-in Middleware

### LoggerLayer

Logs one line per request:

```rust
use toxi::prelude::*;
use toxi::middleware::LoggerLayer;

let router = Router::new();
let service = ServiceBuilder::new()
    .layer(LoggerLayer)
    .service(router);
```

The line goes through the `log` crate at `Info` level (install a logger such
as `env_logger` to see it) and includes:
- Request method and path
- Response status code, or the error and its status
- Response time
- The request id, when `RequestIdLayer` sits above it

```text
GET /users 200 (4ms) rid=0cced0f1-cb46-4746-97e8-59aa5e4c952f
```

### CORS

CORS is a server setting. `Server::with_cors` takes a `CorsConfig` and adds
the headers to every response, errors and `OPTIONS` preflights included. A
request whose `Origin` is in `allowed_origins` gets that origin back with
`Vary: Origin`; any other origin gets no CORS headers. List as many origins as
you need:

```rust,no_run
use toxi::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/", || async { Response::text("hi") });

    Server::new(router)
        .with_cors(CorsConfig {
            allowed_origins: vec!["http://localhost:3000".to_string()],
            allowed_methods: vec!["GET".to_string(), "POST".to_string(), "PUT".to_string(), "DELETE".to_string()],
            allowed_headers: vec!["Content-Type".to_string(), "Authorization".to_string()],
            allow_credentials: true,
            max_age: 3600,
        })
        .listen("127.0.0.1:3000")
        .await
}
```

For development, you can use the permissive config (any origin, method and
header, no credentials):

```rust
use toxi::prelude::*;

let cors = CorsConfig::permissive();
assert_eq!(cors.allowed_origins, vec!["*".to_string()]);
```

For a restrictive default that you customize:

```rust
use toxi::prelude::*;

// no origins, GET and POST, Content-Type only, then add what you need
let cors = CorsConfig::restrictive()
    .allow_origin("https://myapp.com")
    .allow_method("PUT")
    .allow_header("Authorization")
    .credentials()
    .max_age(600);
assert!(cors.allow_credentials);
```

`toxi::middleware::CorsLayer` is tower-http's layer. It is there for plain
`http` services; it does not wrap a Toxi `Router`.

### CompressLayer

Adds gzip or deflate response compression, whichever the client lists first
in `accept-encoding`:

```rust
use toxi::prelude::*;
use toxi::middleware::CompressLayer;

let router = Router::new();
let service = ServiceBuilder::new()
    .layer(CompressLayer::new().level(4).min_size(1024)) // the defaults
    .service(router);
```

Bodies under `min_size`, already encoded responses, and content types that
do not compress well (images, archives) are sent as they are.

### SecurityHeadersLayer

Adds security headers to responses:

```rust
use toxi::prelude::*;
use toxi::middleware::{FrameOptions, SecurityHeadersConfig, SecurityHeadersLayer};

let security_config = SecurityHeadersConfig {
    csp: Some("default-src 'self'".to_string()),
    frame_options: FrameOptions::Deny,
    xss_protection: true,
    ..SecurityHeadersConfig::default()
};

let router = Router::new();
let service = ServiceBuilder::new()
    .layer(SecurityHeadersLayer::new(security_config))
    .service(router);
```

`SecurityHeadersLayer::with_defaults()` sends a `default-src 'self'` CSP, a
one year HSTS with `includeSubDomains`, `x-frame-options: SAMEORIGIN`,
`nosniff`, `x-xss-protection` and a `strict-origin-when-cross-origin`
referrer policy.

### RequestIdLayer

Adds unique request IDs for tracing. An incoming `x-request-id` is kept when
it is sane, otherwise a UUID is generated; either way it is echoed on the
response and readable in handlers as `RequestId`:

```rust
use toxi::prelude::*;
use toxi::middleware::RequestIdLayer;

let router = Router::new();
let service = ServiceBuilder::new()
    .layer(RequestIdLayer::new())
    .service(router);
```

### CsrfLayer

Requires the same token in the `x-csrf-token` header and the `csrf_token`
cookie on `POST`, `PUT`, `PATCH` and `DELETE`, and sets the cookie when it is
missing:

```rust
use toxi::prelude::*;
use toxi::middleware::{CsrfConfig, CsrfLayer};

let router = Router::new();
let service = ServiceBuilder::new()
    .layer(CsrfLayer::new(CsrfConfig {
        exempt_paths: vec!["/webhooks/".to_string()],
        ..CsrfConfig::default()
    }))
    .service(router);
```

### RateLimiter

Implements request rate limiting. It is a sliding-window object you call from
a handler, not a layer:

```rust
use std::sync::LazyLock;
use toxi::prelude::*;
use toxi::middleware::{RateLimitConfig, RateLimiter};

static LIMITER: LazyLock<RateLimiter> = LazyLock::new(|| {
    RateLimiter::new(RateLimitConfig {
        requests_per_minute: 100,
        requests_per_hour: Some(2000),
    })
});

async fn create_order(req: Request) -> Result<Response> {
    let caller = req
        .headers()
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("anonymous");

    // a route name, not the URL path
    if !LIMITER.check(caller, "create_order").await {
        return Err(Error::RateLimited("slow down".to_string()));
    }
    Ok(Response::text("created"))
}
```

`RateLimitConfig::default()` is 60 a minute and 1000 an hour.
`get_remaining(identifier, endpoint)` looks without counting.

### TimeoutMiddleware

Puts a deadline on a future, such as a slow upstream call inside a handler:

```rust
use std::time::Duration;
use toxi::prelude::*;
use toxi::middleware::{TimeoutError, TimeoutMiddleware};

async fn report(_req: Request) -> Result<Response> {
    let deadline = TimeoutMiddleware::new(Duration::from_secs(30));

    match deadline.wrap(build_report()).await {
        Ok(body) => Ok(Response::text(body)),
        Err(TimeoutError::Elapsed) => Err(Error::ServiceUnavailable("report took too long".to_string())),
    }
}

async fn build_report() -> String {
    "done".to_string()
}
```

The server itself has connection-level limits too: `with_head_timeout`,
`with_body_idle_timeout` and `with_body_limit` on `Server`.

## Ordering of Middleware

The order of middleware matters as it affects the request/response flow:

```rust
use toxi::prelude::*;
use toxi::middleware::{CompressLayer, LoggerLayer, RequestIdLayer, SecurityHeadersLayer};

let router = Router::new();
let service = ServiceBuilder::new()
    .layer(RequestIdLayer::new())                // 1. Add request ID first
    .layer(LoggerLayer)                          // 2. Log after request ID is set
    .layer(SecurityHeadersLayer::with_defaults()) // 3. Headers on every answer, errors too
    .layer(CompressLayer::new())                 // 4. Compress the handler's body
    .service(router);                            // 5. Finally reach the router
```

The first `.layer()` is the outermost. In the request flow, middleware executes in the order listed. In the response flow, middleware executes in reverse order.

## Custom Middleware

You can create custom middleware by implementing the `Layer` and `Service`
traits over Toxi's `Request`. A `Router` used as a service answers
`http::Response<Body>`, `HttpResponse` in the prelude, and so do the layers
over it. Bounding the inner service with `S::Response: IntoServiceResponse`
and passing its future through `normalize` gives you a `Response` and an
`Error` to work with, whatever sits underneath:

```rust,no_run
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use toxi::prelude::*;
use toxi::HeaderValue;
use toxi::core::service::{into_error, normalize, BoxError, IntoServiceResponse};
use toxi::middleware::tower::{Layer, Service};

// Define your middleware service
#[derive(Clone)]
pub struct CustomMiddleware<S> {
    inner: S,
}

impl<S> Service<Request> for CustomMiddleware<S>
where
    S: Service<Request> + Clone + Send + 'static,
    S::Future: Send + 'static,
    S::Response: IntoServiceResponse,
    S::Error: Into<BoxError> + 'static,
{
    type Response = HttpResponse;
    type Error = Error;
    type Future = Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<()>> {
        self.inner.poll_ready(cx).map_err(into_error)
    }

    fn call(&mut self, mut req: Request) -> Self::Future {
        // Pre-processing: modify request if needed
        req.headers_mut().insert("x-custom-header", HeaderValue::from_static("custom-value"));

        let clone = self.inner.clone();
        let mut inner = std::mem::replace(&mut self.inner, clone);

        Box::pin(async move {
            // Call the next service in the chain
            let mut response = normalize(inner.call(req)).await?;

            // Post-processing: modify response if needed
            response.headers_mut().insert("x-handled-by", HeaderValue::from_static("custom"));

            Ok(response.into_inner())
        })
    }
}

// Define the layer that wraps services with your middleware
#[derive(Clone, Default)]
pub struct CustomMiddlewareLayer;

impl<S> Layer<S> for CustomMiddlewareLayer {
    type Service = CustomMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        CustomMiddleware { inner }
    }
}

// Usage
#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/", || async { Response::text("hi") });

    let service = ServiceBuilder::new()
        .layer(CustomMiddlewareLayer)
        .service(router);

    Server::new(service).listen("127.0.0.1:3000").await
}
```

### Function-based Middleware

For simpler cases, tower's `map_request` and `map_response` take a closure
and keep the request and response types:

```rust
use toxi::prelude::*;
use toxi::HeaderValue;

let router = Router::new();
let service = ServiceBuilder::new()
    .map_request(|mut req: Request| {
        req.headers_mut().insert("x-seen", HeaderValue::from_static("1"));
        req
    })
    .map_response(|mut res: Response| {
        res.headers_mut().insert("x-handled-by", HeaderValue::from_static("toxi"));
        res
    })
    .service(router);
```

## Authentication Middleware

`toxi::auth::middleware::AuthLayer` (feature `auth`, on by default) checks
`Authorization: Bearer <jwt>`, answers a 401 response with
`WWW-Authenticate: Bearer` when it is missing or invalid (CORS preflights pass
without one), and puts the verified `Claims` in the request extensions:

```rust,no_run
use toxi::prelude::*;
use toxi::auth::middleware::AuthLayer;
use toxi::auth::Claims;

async fn me(req: Request) -> Result<Response> {
    let claims = req
        .extensions()
        .get::<Claims>()
        .ok_or_else(|| Error::Unauthorized("not signed in".to_string()))?;
    Ok(Response::text(claims.sub.clone()))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/me", me);

    let secret = std::env::var("JWT_SECRET").expect("JWT_SECRET is not set");
    let service = ServiceBuilder::new()
        .layer(AuthLayer::new(secret))
        .service(router);

    Server::new(service).listen("127.0.0.1:3000").await
}
```

To write your own check, a service that returns early looks like this:

```rust,no_run
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use toxi::prelude::*;
use toxi::core::service::{into_error, normalize, BoxError, IntoServiceResponse};
use toxi::middleware::tower::Service;

#[derive(Clone)]
pub struct ApiTokenMiddleware<S> {
    inner: S,
    expected: String,
}

impl<S> Service<Request> for ApiTokenMiddleware<S>
where
    S: Service<Request> + Clone + Send + 'static,
    S::Future: Send + 'static,
    S::Response: IntoServiceResponse,
    S::Error: Into<BoxError> + 'static,
{
    type Response = HttpResponse;
    type Error = Error;
    type Future = Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<()>> {
        self.inner.poll_ready(cx).map_err(into_error)
    }

    fn call(&mut self, req: Request) -> Self::Future {
        let token = req
            .headers()
            .get("authorization")
            .and_then(|h| h.to_str().ok())
            .and_then(|h| h.strip_prefix("Bearer "));

        // a static shared token; use AuthLayer for JWTs
        if token == Some(self.expected.as_str()) {
            let clone = self.inner.clone();
            let mut inner = std::mem::replace(&mut self.inner, clone);
            return Box::pin(async move { Ok(normalize(inner.call(req)).await?.into_inner()) });
        }

        // Authentication failed, the server turns this into a 401
        Box::pin(async { Err(Error::Unauthorized("missing or invalid token".to_string())) })
    }
}
```

## Complete Middleware Example

Here's a complete example showing how to use multiple middleware components:

```rust,no_run
use toxi::prelude::*;
use toxi::middleware::{CompressLayer, LoggerLayer, RequestIdLayer, SecurityHeadersLayer};

async fn handler(_req: Request) -> Result<Response> {
    Ok(toxi::json_response!({
        "message": "Hello from Toxi with middleware!",
        "timestamp": chrono::Utc::now().to_rfc3339()
    }))
}

async fn protected_handler(_req: Request) -> Result<Response> {
    Ok(toxi::json_response!({
        "message": "This is a protected endpoint",
        "status": "authorized"
    }))
}

#[tokio::main]
async fn main() -> Result<()> {
    println!("Starting Toxi server with middleware...");

    let mut router = Router::new();
    router.get("/", handler);
    router.get("/protected", protected_handler);

    // Apply middleware in the correct order
    let service = ServiceBuilder::new()
        .layer(RequestIdLayer::new())                 // Tag every request
        .layer(LoggerLayer)                           // Log all requests
        .layer(SecurityHeadersLayer::with_defaults()) // Security headers
        .layer(CompressLayer::new())                  // Compress responses
        .service(router);

    println!("Server listening on http://127.0.0.1:3000");
    println!("Middleware applied: RequestId, Logger, SecurityHeaders, Compression, CORS");
    println!("Try: curl http://localhost:3000/");

    Server::new(service)
        .with_cors(CorsConfig::permissive()) // Allow cross-origin requests
        .listen("127.0.0.1:3000")
        .await
}
```

## Error Handling in Middleware

Middleware can catch and handle errors from downstream services:

```rust,no_run
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use toxi::prelude::*;
use toxi::core::service::{into_error, normalize, BoxError, IntoServiceResponse};
use toxi::middleware::tower::Service;

#[derive(Clone)]
pub struct ErrorHandlingMiddleware<S> {
    inner: S,
}

impl<S> Service<Request> for ErrorHandlingMiddleware<S>
where
    S: Service<Request> + Clone + Send + 'static,
    S::Future: Send + 'static,
    S::Response: IntoServiceResponse,
    S::Error: Into<BoxError> + 'static,
{
    type Response = HttpResponse;
    type Error = Error;
    type Future = Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<()>> {
        self.inner.poll_ready(cx).map_err(into_error)
    }

    fn call(&mut self, req: Request) -> Self::Future {
        let clone = self.inner.clone();
        let mut inner = std::mem::replace(&mut self.inner, clone);

        Box::pin(async move {
            match normalize(inner.call(req)).await {
                Ok(response) => Ok(response.into_inner()),
                Err(error) => {
                    // every toxi::Error knows its status
                    let status_code = error.status_code();

                    // 5xx detail stays out of the body outside development
                    let message = toxi::error::client_message(&error);

                    Ok(Response::json_val(json!({
                        "error": status_code.as_str(),
                        "message": message
                    }))
                    .with_status(status_code)
                    .into_inner())
                }
            }
        })
    }
}
```

Without such a layer the server already answers an `Err` with its status
and a `{"error": ...}` JSON body.

## Best Practices

1. **Order Matters**: Place authentication/authorization middleware early in the chain, and caching below it
2. **Cost**: Be mindful of the work each middleware adds per request
3. **Error Handling**: Implement proper error handling in your middleware
4. **Logging**: Use structured logging for better observability
5. **Security**: Apply security headers and validations consistently
6. **Resource Cleanup**: Ensure middleware properly cleans up resources
7. **Testing**: Test middleware in isolation and integration
