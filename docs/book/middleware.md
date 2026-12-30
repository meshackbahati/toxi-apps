# Middleware

Middleware is code that runs around your handlers: it sees the request on
the way in and the response on the way out. In Toxi a middleware is a
`tower::Layer`. You stack layers with `ServiceBuilder` around a `Router`,
and the result is a service you hand to `Server::new`. The ready-made
layers (request ids, access logs, metrics, security headers, CSRF,
compression, response caching) come from `toxi-middleware`; JWT and session
layers come from `toxi-auth`. CORS is not a layer at all: it is a setting on
the server.

## Enabling it

`toxi-middleware` is always part of the facade, as `toxi::middleware`:

```toml
[dependencies]
toxi = "4"
tokio = { version = "1", features = ["full"] }
```

`toxi::prelude::*` brings in `ServiceBuilder`, `LoggerLayer`, `CacheLayer`,
`CacheConfig`, `MetricsLayer`, `RequestIdLayer` and `RequestId`. The rest
(`SecurityHeadersLayer`, `CsrfLayer`, `CompressLayer`, `RateLimiter`,
`TimeoutMiddleware` and their config types) are imported from
`toxi::middleware`. `tower` itself is re-exported as `toxi::middleware::tower`,
so writing your own layer needs no extra dependency.

Two facade features touch middleware:

| Feature | Adds |
|---|---|
| `database` (default) | `RateLimiter::with_db`, which also writes counts to a `rate_limits` table |
| `tower-http-full` (in `full`) | every tower-http layer, and the `toxi::middleware::CompressionLayer` re-export |

None of the Toxi layers on this page need `tower-http-full`. It only matters
if you want tower-http's own layers, which work on plain `http` services and
do not wrap a Toxi `Router` (see [Gotchas](#gotchas)). `AuthLayer` and
`SessionLayer` come with the `auth` feature, which is on by default.

## A whole program

```rust,no_run
use toxi::prelude::*;
use toxi::middleware::{CompressLayer, SecurityHeadersLayer};

async fn hello(_req: Request) -> Result<Response> {
    Ok(Response::text("hi"))
}

async fn whoami(req: Request) -> Result<Response> {
    let id = req
        .extensions()
        .get::<RequestId>()
        .map(RequestId::as_str)
        .unwrap_or("none");
    Ok(Response::text(format!("request {id}")))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/", hello);
    router.get("/whoami", whoami);

    // first .layer() is the outermost
    let service = ServiceBuilder::new()
        .layer(RequestIdLayer::new())
        .layer(LoggerLayer)
        .layer(SecurityHeadersLayer::with_defaults())
        .layer(CompressLayer::new())
        .service(router);

    Server::new(service)
        .with_cors(CorsConfig::permissive())
        .listen("127.0.0.1:3000")
        .await
}
```

`LoggerLayer` writes through the `log` crate at `Info` level, so you only
see its lines with a logger installed (for example `env_logger`).

## How a stack runs

`ServiceBuilder::new().layer(A).layer(B).service(router)` builds `A(B(router))`.
A request passes A, then B, then reaches the router; the response comes back
through B, then A. A layer may also answer on its own without calling the
layers below it (a CSRF failure, a cache hit).

You can check a stack without a socket. `toxi_testing::TestServer` calls any
`Service<Request>` whose response is a `Response` or an `http::Response`, in
process:

```rust
use toxi::prelude::*;
use toxi::middleware::SecurityHeadersLayer;
use toxi_testing::{TestRequest, TestServer};

async fn hello(_req: Request) -> Result<Response> {
    Ok(Response::text("hi"))
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() {
let mut router = Router::new();
router.get("/", hello);

let service = ServiceBuilder::new()
    .layer(RequestIdLayer::new())
    .layer(SecurityHeadersLayer::with_defaults())
    .service(router);

let mut server = TestServer::new(service);
let res = server
    .call(TestRequest::get("/").header("x-request-id", "abc-123").build_toxi())
    .await
    .unwrap();

assert_eq!(res.headers()["x-request-id"], "abc-123");
assert_eq!(res.headers()["x-frame-options"], "SAMEORIGIN");
# }
```

An order that works for the built-in layers:

```rust
use toxi::prelude::*;
use toxi::middleware::{CompressLayer, CsrfLayer, SecurityHeadersLayer};
# async fn hello(_req: Request) -> Result<Response> { Ok(Response::text("hi")) }
# fn main() {
# let mut router = Router::new();
# router.get("/", hello);

let service = ServiceBuilder::new()
    .layer(RequestIdLayer::new())
    .layer(LoggerLayer)
    .layer(MetricsLayer)
    .layer(SecurityHeadersLayer::with_defaults())
    .layer(CsrfLayer::with_defaults())
    .layer(CacheLayer::new(CacheConfig::default()))
    .layer(CompressLayer::new())
    .service(router);
# let _ = service;
# }
```

- `RequestIdLayer` above `LoggerLayer`, or log lines carry no `rid=`.
- `CacheLayer` below `CsrfLayer` and any auth layer: a hit returns straight
  away and skips everything beneath it.
- `CompressLayer` last, next to the router, so it sees the handler's body.

## The built-in layers

### Request ids

`RequestIdLayer::new()` keeps the caller's `x-request-id` when it is 1 to
128 visible ASCII characters with no `"` or `\`, and otherwise makes a new
UUIDv4. The id goes into the request extensions as `RequestId` (read it as
in `whoami` above, `as_str()` gives the text) and back out as `x-request-id`
on the response.

### Access logs

`LoggerLayer` is a unit struct, used as `LoggerLayer`. One line per request:

```text
GET /users 200 (4ms) rid=0cced0f1-cb46-4746-97e8-59aa5e4c952f
POST /users 400 Bad request: name is required (1ms) rid=...
```

### Metrics

`MetricsLayer` records each request's path, duration and outcome (a status
of 400 or more, or an error, is a failure) in `toxi::utils::GLOBAL_METRICS`,
and counts requests in flight. Serve them for Prometheus:

```rust
use toxi::prelude::*;

async fn metrics(_req: Request) -> Result<Response> {
    Ok(Response::text(toxi::utils::render_prometheus()))
}
# fn main() {
# let mut router = Router::new();
# router.get("/metrics", metrics);
# let _ = ServiceBuilder::new().layer(MetricsLayer).service(router);
# }
```

Paths are recorded as sent, so `/users/1` and `/users/2` are separate
entries. At most 1024 paths are tracked; the rest are counted under
`<other>`.

### Security headers

```rust
use toxi::middleware::{FrameOptions, SecurityHeadersConfig, SecurityHeadersLayer};

let _defaults = SecurityHeadersLayer::with_defaults();

let _custom = SecurityHeadersLayer::new(SecurityHeadersConfig {
    csp: Some("default-src 'self'; img-src https:".to_string()),
    frame_options: FrameOptions::Deny,
    ..SecurityHeadersConfig::default()
});
```

| Field | Default | Header |
|---|---|---|
| `csp` | `Some("default-src 'self'")` | `content-security-policy` |
| `hsts_max_age` | `Some(31536000)` | `strict-transport-security: max-age=N; includeSubDomains` |
| `frame_options` | `SameOrigin` | `x-frame-options` (`Allow` sends none) |
| `content_type_options` | `true` | `x-content-type-options: nosniff` |
| `xss_protection` | `true` | `x-xss-protection: 1; mode=block` |
| `referrer_policy` | `Some("strict-origin-when-cross-origin")` | `referrer-policy` |

`None` or `false` leaves a header off. Each one replaces whatever the
handler set. HSTS always includes `includeSubDomains`, so every subdomain
must serve HTTPS before you send it for a year.

### CSRF

`POST`, `PUT`, `PATCH` and `DELETE` must carry the same token in the
`x-csrf-token` header and the `csrf_token` cookie. A request without the
cookie gets one on its response
(`HttpOnly; Secure; SameSite=Strict; Path=/`). A missing token is
`Error::BadRequest("Missing CSRF token")`, a mismatch is
`Error::BadRequest("Invalid CSRF token")`, and the handler does not run.

```rust
use toxi::prelude::*;
use toxi::middleware::{CsrfConfig, CsrfLayer};
use toxi_testing::{TestRequest, TestServer};

async fn save(_req: Request) -> Result<Response> {
    Ok(Response::text("saved"))
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() {
let mut router = Router::new();
router.get("/form", save);
router.post("/form", save);
router.post("/webhooks/stripe", save);

let csrf = CsrfLayer::new(CsrfConfig {
    exempt_paths: vec!["/webhooks/".to_string()],
    ..CsrfConfig::default()
});
let mut server = TestServer::new(ServiceBuilder::new().layer(csrf).service(router));

// a GET hands out the cookie
let page = server.call(TestRequest::get("/form").build_toxi()).await.unwrap();
let cookie = page.headers()["set-cookie"].to_str().unwrap();
assert!(cookie.starts_with("csrf_token="));

// a POST without the token never reaches the handler
let err = server.call(TestRequest::post("/form").build_toxi()).await.err().unwrap();
assert_eq!(err.status_code(), StatusCode::BAD_REQUEST);

// exempt prefix
assert!(server.call(TestRequest::post("/webhooks/stripe").build_toxi()).await.is_ok());
# }
```

The cookie is `HttpOnly`, so page JavaScript cannot read it. Render the
token into the page from the server (a hidden field or a meta tag) and send
it back in `x-csrf-token`. `exempt_paths` are prefixes: `"/web"` also
matches `/webhooks` and `/website`, so end them with `/` where it matters.

### Compression

`CompressLayer` gzips or deflates the response, whichever the client's
`accept-encoding` lists first (`br` and `q=0` entries are ignored).

```rust
use toxi::prelude::*;
use toxi::middleware::CompressLayer;
use toxi_testing::{TestRequest, TestServer};

async fn big(_req: Request) -> Result<Response> {
    Ok(Response::text("toxi ".repeat(1000)))
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() {
let mut router = Router::new();
router.get("/", big);

let layer = CompressLayer::new().level(6).min_size(1024); // defaults: 4, 1024
let mut server = TestServer::new(ServiceBuilder::new().layer(layer).service(router));

let res = server
    .call(TestRequest::get("/").header("accept-encoding", "gzip").build_toxi())
    .await
    .unwrap();
assert_eq!(res.headers()["content-encoding"], "gzip");
# }
```

It leaves alone responses that already have `content-encoding`, bodies
under `min_size`, bodies that would not shrink, and content types other
than `text/*` or ones containing `json`, `javascript`, `xml`, `html`,
`yaml`, `csv`, `wasm` or `x-shellscript`. The whole body is held in memory
while it is compressed, so serve large downloads with a type outside that
list. `vary: accept-encoding` is added whenever the client offered an
encoding.

### Response cache

`CacheLayer` keeps successful responses in memory, shared by every clone of
the layer, and serves them again with `x-cache: HIT` and `age`.

```rust
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use toxi::prelude::*;
use toxi_testing::{TestRequest, TestServer};

static CALLS: AtomicUsize = AtomicUsize::new(0);

async fn report(_req: Request) -> Result<Response> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    Ok(Response::text("expensive"))
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() {
let mut router = Router::new();
router.get("/report", report);

let cache = CacheLayer::builder()
    .max_entries(5_000)
    .max_bytes(32 * 1024 * 1024)
    .default_ttl(Duration::from_secs(60))
    .build();
let mut server = TestServer::new(ServiceBuilder::new().layer(cache).service(router));

server.call(TestRequest::get("/report").build_toxi()).await.unwrap();
let second = server.call(TestRequest::get("/report").build_toxi()).await.unwrap();

assert_eq!(second.headers()["x-cache"], "HIT");
assert_eq!(CALLS.load(Ordering::SeqCst), 1);
# }
```

| Setting | Default |
|---|---|
| `max_entries` | 1000 |
| `max_bytes` | 64 MiB (bodies, headers and keys) |
| `max_body_bytes` | 1 MiB per body |
| `default_ttl` | 300 s, overridden by the response's `cache-control: max-age` |
| `cache_get` / `cache_post` | `true` / `false` |

The key is the method, the full URI with query, and `accept-encoding` (plus
a hash of the body for `POST`). Never stored: error statuses, responses
with `set-cookie`, `cache-control` of `no-store`, `private`, `no-cache` or
`max-age=0`, a `vary` naming anything but `accept-encoding`, and streamed
bodies. A request with `cache-control: no-store` bypasses the cache;
`no-cache` skips the lookup but stores the fresh response.

## Helpers that are not layers

### Rate limiting

`RateLimiter` is a sliding window counter you call yourself, from a handler
or from a layer of your own ([Production](./production.md#security-hardening)
wraps one in a router layer).

```rust
use std::sync::LazyLock;
use toxi::prelude::*;
use toxi::middleware::{RateLimitConfig, RateLimiter};

static LIMITER: LazyLock<RateLimiter> = LazyLock::new(|| {
    RateLimiter::new(RateLimitConfig {
        requests_per_minute: 30,
        requests_per_hour: Some(500),
    })
});

async fn create_order(req: Request) -> Result<Response> {
    let caller = req
        .headers()
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("anonymous");

    if !LIMITER.check(caller, "create_order").await {
        return Err(Error::RateLimited("slow down".into()));
    }
    Ok(Response::text("created"))
}
# fn main() { let mut r = Router::new(); r.post("/orders", create_order); }
```

`check` counts the request when it allows it, so call it once per request;
`get_remaining` looks without counting. Pass a route name as the second
argument, not the URL path, or `/users/1` and `/users/2` get separate
allowances. `RateLimitConfig::default()` is 60 a minute and 1000 an hour.
Idle callers are dropped over time; `cleanup()` drops them now.

### Timeouts

`TimeoutMiddleware` puts a deadline on any future. Wrap the slow call inside
a handler so you decide what the client gets:

```rust
use std::time::Duration;
use toxi::prelude::*;
use toxi::middleware::TimeoutMiddleware;

async fn upstream() -> String {
    tokio::time::sleep(Duration::from_secs(60)).await;
    "late".into()
}

async fn proxy(_req: Request) -> Result<Response> {
    match TimeoutMiddleware::new(Duration::from_millis(10)).wrap(upstream()).await {
        Ok(body) => Ok(Response::text(body)),
        Err(_elapsed) => Err(Error::ServiceUnavailable("upstream timed out".into())),
    }
}
# #[tokio::main(flavor = "current_thread")]
# async fn main() {
# let err = proxy(toxi_testing::TestRequest::get("/").build_toxi()).await.err().unwrap();
# assert_eq!(err.status_code(), StatusCode::SERVICE_UNAVAILABLE);
# }
```

`TimeoutMiddleware::seconds(5)` is the shorthand. The only error is
`TimeoutError::Elapsed`.

## Authentication and sessions

`toxi::auth` has two tower layers that go in the same `ServiceBuilder`.

`AuthLayer::new(secret)` requires an `Authorization: Bearer` JWT on every
request. A valid token puts its `Claims` in the request extensions (and the
subject as an `i64`, when it parses). A missing or bad one gets a `401`
response with `WWW-Authenticate: Bearer`, as a response rather than an `Err`,
so the layers above it still add their headers. A CORS preflight (`OPTIONS`
with `Origin` and `Access-Control-Request-Method`) passes through without a
token.

```rust
use toxi::prelude::*;
use toxi::auth::{create_token, middleware::AuthLayer, Claims};
use toxi_testing::{TestRequest, TestServer};

async fn me(req: Request) -> Result<Response> {
    let sub = req.extensions().get::<Claims>().map(|c| c.sub.clone()).unwrap_or_default();
    Ok(Response::text(sub))
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() {
let secret = "a-long-random-signing-secret".to_string();

let mut router = Router::new();
router.get("/me", me);

let service = ServiceBuilder::new()
    .layer(AuthLayer::new(secret.clone()))
    .service(router);
let mut server = TestServer::new(service);

let denied = server.call(TestRequest::get("/me").build_toxi()).await.unwrap();
assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
assert_eq!(denied.headers()["www-authenticate"], "Bearer");

let token = create_token("42".to_string(), &secret, 3600).unwrap();
let res = server
    .call(TestRequest::get("/me").header("authorization", format!("Bearer {token}")).build_toxi())
    .await
    .unwrap();
assert_eq!(res.status(), StatusCode::OK);
# }
```

`SessionLayer` loads the session named by the `toxi_session` cookie and
puts it in the extensions as `Arc<Session>`, with the user id as a `String`
(and an `i64` when it parses). It refreshes the cookie on responses to
requests that carried a live session. It does not create sessions: do that
at sign-in with `SessionManager` and set the cookie yourself.

```rust
use std::sync::Arc;
use toxi::prelude::*;
use toxi::auth::{InMemorySessionStore, SessionLayer};
# async fn hello(_req: Request) -> Result<Response> { Ok(Response::text("hi")) }
# fn main() {
# let mut router = Router::new();
# router.get("/", hello);

let store = Arc::new(InMemorySessionStore::new());

// secure + http_only cookie, one hour; or SessionLayer::new(store, secure, http_only, ttl_secs)
let service = ServiceBuilder::new()
    .layer(SessionLayer::with_defaults(store))
    .service(router);
# let _ = service;
# }
```

Both wrap everything below them. To guard only some routes, use a router
layer (next section) or check the claims in the handler. See
[Authentication](./authentication.md) for issuing tokens and sessions.

## Writing your own

There are two places a layer of your own can go.

### Around some routes: `Router::layer`

`Router::layer` takes a layer whose service implements
`toxi::router::Endpoint`: request in, boxed future of `Result<Response>`
out. It wraps the routes registered **after** the call; routes added before
stay unwrapped. The built-in layers are tower services, not `Endpoint`s, so
they go in a `ServiceBuilder`, not here.

This one checks a JWT on the private routes only:

```rust
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use toxi::prelude::*;
use toxi::auth::{Claims, JwtManager};
use toxi::middleware::tower::Layer;
use toxi::router::Endpoint;
use toxi_testing::{TestRequest, TestServer};

type BoxFut = Pin<Box<dyn Future<Output = Result<Response>> + Send>>;

struct RequireJwt<E> {
    inner: E,
    jwt: Arc<JwtManager>,
}

impl<E: Endpoint> Endpoint for RequireJwt<E> {
    fn call(&self, mut req: Request) -> BoxFut {
        let verified = req
            .headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(|token| self.jwt.verify(token));

        match verified {
            Some(Ok(claims)) => {
                req.extensions_mut().insert(claims);
                self.inner.call(req)
            }
            _ => Box::pin(async { Err(Error::Unauthorized("sign in first".into())) }),
        }
    }
}

struct RequireJwtLayer(Arc<JwtManager>);

impl<E> Layer<E> for RequireJwtLayer {
    type Service = RequireJwt<E>;
    fn layer(&self, inner: E) -> Self::Service {
        RequireJwt { inner, jwt: self.0.clone() }
    }
}

async fn home(_req: Request) -> Result<Response> {
    Ok(Response::text("public"))
}

async fn account(req: Request) -> Result<Response> {
    let claims = req.extensions().get::<Claims>().expect("set by RequireJwt");
    Ok(Response::text(format!("user {}", claims.sub)))
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() {
let jwt = Arc::new(JwtManager::new("a-long-random-signing-secret".into()));

let mut router = Router::new();
router.get("/", home); // before the layer: open

let mut router = router.layer(RequireJwtLayer(jwt.clone()));
router.get("/account", account); // after: guarded

let mut server = TestServer::new(router);
assert!(server.call(TestRequest::get("/").build_toxi()).await.is_ok());

let err = server.call(TestRequest::get("/account").build_toxi()).await.err().unwrap();
assert_eq!(err.status_code(), StatusCode::UNAUTHORIZED);

let token = jwt.generate_token(&Claims::new("7".into(), 3600)).unwrap();
let ok = server
    .call(TestRequest::get("/account").header("authorization", format!("Bearer {token}")).build_toxi())
    .await;
assert!(ok.is_ok());
# }
```

### Around everything: a tower `Service`

A layer for `ServiceBuilder` returns a `tower::Service<Request>`, and it must
be `Clone`. A `Router` used as a service answers `http::Response<Body>`
(`HttpResponse` in the prelude), and so do the toxi layers over it. Bound the
service you wrap with `S::Response: IntoServiceResponse` and pass its future
through `normalize`, from `toxi::core::service`: that gives a `Response` and an
`Error` whatever sits underneath, a router, a toxi layer or a tower-http one.

A handler's `Err` passes back up through the layers as an `Err`, and the
server turns it into a response at the end. `RequestIdLayer` and
`SecurityHeadersLayer` render an error into that response themselves and add
their headers to it, but a layer of your own that only looks at `Ok`
responses misses every error. This small layer turns errors into responses
early, so whatever sits above it sees a normal response:

```rust
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use toxi::prelude::*;
use toxi::core::service::{into_error, normalize, BoxError, IntoServiceResponse};
use toxi::middleware::tower::{Layer, Service};
use toxi::middleware::SecurityHeadersLayer;
use toxi_testing::{TestRequest, TestServer};

#[derive(Clone)]
struct CatchErrors<S>(S);

impl<S> Service<Request> for CatchErrors<S>
where
    S: Service<Request>,
    S::Future: Send + 'static,
    S::Response: IntoServiceResponse,
    S::Error: Into<BoxError> + 'static,
{
    type Response = HttpResponse;
    type Error = Error;
    type Future = Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<()>> {
        self.0.poll_ready(cx).map_err(into_error)
    }

    fn call(&mut self, req: Request) -> Self::Future {
        let fut = normalize(self.0.call(req));
        Box::pin(async move { Ok(fut.await.unwrap_or_else(Response::from).into_inner()) })
    }
}

#[derive(Clone)]
struct CatchErrorsLayer;

impl<S> Layer<S> for CatchErrorsLayer {
    type Service = CatchErrors<S>;
    fn layer(&self, inner: S) -> Self::Service {
        CatchErrors(inner)
    }
}

async fn missing(_req: Request) -> Result<Response> {
    Err(Error::NotFound("no such page".into()))
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() {
let mut router = Router::new();
router.get("/gone", missing);

let service = ServiceBuilder::new()
    .layer(RequestIdLayer::new())
    .layer(SecurityHeadersLayer::with_defaults())
    .layer(CatchErrorsLayer)
    .service(router);

let res = TestServer::new(service)
    .call(TestRequest::get("/gone").build_toxi())
    .await
    .unwrap();
assert_eq!(res.status(), StatusCode::NOT_FOUND);
assert!(res.headers().contains_key("x-request-id"));
assert!(res.headers().contains_key("content-security-policy"));
# }
```

`Response::from(error)` renders the same body the server would.

## CORS

CORS is configured on the server with `Server::with_cors(CorsConfig)`, not
with a layer. The server adds the headers to every response, including the
ones it renders from a handler's `Err`, and the router answers an `OPTIONS`
request that has no handler of its own with `204 No Content`, so preflights
work without a route. `AuthLayer` lets preflights through without a token.

```rust,no_run
use toxi::prelude::*;
# async fn hello(_req: Request) -> Result<Response> { Ok(Response::text("hi")) }

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/", hello);

    let cors = CorsConfig {
        allowed_origins: vec!["https://app.example.com".to_string()],
        allowed_methods: vec!["GET".to_string(), "POST".to_string()],
        allowed_headers: vec!["content-type".to_string(), "authorization".to_string()],
        allow_credentials: true,
        max_age: 3600,
    };

    Server::new(router).with_cors(cors).listen("127.0.0.1:3000").await
}
```

| Constructor | Origins | Methods | Headers | Credentials |
|---|---|---|---|---|
| `CorsConfig::permissive()` (= `default()`) | `*` | GET, POST, PUT, DELETE, OPTIONS, PATCH | `*` | no |
| `CorsConfig::restrictive()` | none | GET, POST | `Content-Type` | no |

Builder methods `allow_origin`, `allow_method`, `allow_header`,
`credentials()` and `max_age(secs)` add to a config:

```rust
use toxi::prelude::*;

let cors = CorsConfig::restrictive()
    .allow_origin("https://app.example.com")
    .allow_header("authorization")
    .credentials();
assert_eq!(cors.allowed_origins, ["https://app.example.com"]);
```

Each response is matched against the request's `Origin`. A listed origin is
sent back in `access-control-allow-origin` with `Vary: Origin`, and you can
list as many as you need. An origin that is not listed gets no CORS headers
and the browser refuses the response. `"*"` allows every origin and is sent
as `*`, except with `credentials()`, where the request's own origin is sent
back because browsers reject `*` alongside credentials. `allow_origin` with a
specific origin removes the `"*"` that `permissive()` starts with.

## Gotchas

- tower-http's `CorsLayer` and `CompressionLayer`, re-exported from
  `toxi::middleware`, change the response body type. They work on plain
  `http` services and wrap neither a `Router` nor a `ServiceBuilder` stack
  around one. Use `Server::with_cors` and `CompressLayer`.
- The built-in layers are tower services, not `Endpoint`s, so
  `Router::layer` does not accept them. `Router::layer` also wraps only
  routes registered after the call.
- A layer of your own sees a handler's error as an `Err`. Convert it to a
  response inside the stack, as `CatchErrors` does, if the layer adds
  headers.
- `CacheLayer` above an auth or CSRF layer would serve cached responses
  without running them. Keep it below.
- `MetricsLayer` and `RateLimiter` key on what you give them: raw paths for
  metrics, your identifier and route name for the limiter. Unbounded keys
  make unbounded entries (metrics stop at 1024 paths).
- `LoggerLayer` is silent until a `log` logger is installed.
