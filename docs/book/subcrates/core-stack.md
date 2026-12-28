# Core Stack Crates

## `toxi`

Use when you want a single entry point for framework features.

Main exports:

- `toxi_core::*`
- always: `middleware` (toxi-middleware), `config` (toxi-config), `json_response!`
- feature-gated re-exports (`db`, `auth`, `queue`, `cache`, `realtime`, `template`, `mail`, `storage`, `security`, `utils`, `openapi`, `multipart`, `client`)
- `prelude` module

## `toxi-core`

Primary APIs:

- modules: `error`, `extract`, `request`, `response`, `router`, `server`, `tls`, `types`, `versioning`, `cookie`, `json`, `params`, `deadline`, `trace`, `serverless`
- feature-gated modules: `ws`, `multipart`, `client`, `grpc`
- key re-exports:
- `Router`, `Server`
- `Request`, `Response`
- extractors: `Json`, `Path`, `Query`, `State`, `Form`, `Cookies`, `RawBody`, `WebSocketUpgrade`, `PathParams`
- `Body`, the request and response body type

Typical scenario:

1. create `Router`
2. register routes
3. start `Server` (`Server::new(router).listen("127.0.0.1:3000")`)

## `toxi-middleware`

Main APIs:

- `LoggerLayer`
- `MetricsLayer`
- `CompressLayer`
- `RequestIdLayer`
- `SecurityHeadersLayer`
- `CsrfLayer`
- `RateLimiter`
- `TimeoutMiddleware`
- `CacheLayer`

Use to compose middleware with `ServiceBuilder` (re-exported from tower). `RateLimiter` and `TimeoutMiddleware` are helpers you call from a handler, not layers. CORS is `Server::with_cors` in toxi-core.

## `toxi-config`

Typed config structs:

- `Config`
- `AppConfig`
- `ServerConfig`
- `DatabaseConfig`
- `CacheConfig`
- `QueueConfig`
- `SecurityConfig`

Use for environment-aware startup configuration.

## `toxi-utils`

Main utility groups:

- date helpers
- id generation (`generate_id`, `generate_uuid`, `generate_short_id`, `generate_numeric_id`)
- string helpers (`slugify`, `truncate`, `capitalize`, `random_string`, `camel_case`, `snake_case`)
- input validation helpers
- metrics: `GLOBAL_METRICS`, `render_prometheus` (fed by `MetricsLayer`)
