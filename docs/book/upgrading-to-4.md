# Upgrading to 4.0

Every crate in the framework moves to 4.0 together, so bump them as a set:

```toml
[dependencies]
toxi = { version = "4", features = ["full"] }
```

Most applications need changes in three places: the feature list, a handful of
renamed types, and anywhere a return value was being ignored. Work through the
sections that match what you use.

## Features are narrower by default

`default` is now `database`, `auth`, `templates`, `utils`. `queue`, `cache`,
`realtime`, `mail`, `storage`, `graphql`, `plugin` and `security` are opt-in.
`features = ["full"]` gets you the old set and is the one-line answer if you do
not want to think about it yet.

A few splits worth knowing if you are trimming rather than using `full`:

- `auth` no longer brings OAuth2 or the Redis session store. Add `auth-oauth2`
  and `auth-redis`.
- `auth` no longer implies `database`. With both, which is the default, nothing
  changes. With `auth` alone you get JWT, sessions, OAuth2 and password hashing,
  and no ORM is compiled.
- `storage` is local files only. S3 is `storage-s3`.
- `sqlx::query!`, `query_as!` and `migrate!` reached through `toxi_db::sqlx`
  need `sqlx-full`.
- `RateLimiter::with_db` needs `db-rate-limit`, and the tower-http layers past
  `cors`, including the re-exported `CompressionLayer`, need `tower-http-full`.

## `Body` means the response body

`extract::Body<T>` is `extract::RawBody<T>`. `Body` at the crate root and in the
prelude is the response body type that the rest of the framework already uses.

```rust,ignore
// 3.x, no longer compiles
async fn create(Body(payload): Body<String>) -> Result<Response> { ... }
```

```rust
# use toxi::prelude::*;
async fn create(RawBody(payload): RawBody<String>) -> Result<Response> {
    Ok(Response::text(format!("{} bytes", payload.len())))
}
```

The response side is the same `Body`: a concrete type with `Body::from` for
bytes, strings and vectors, and `Body::empty()`. Code that built
`http_body_util::Full::new(..).boxed()` by hand passes `Body::from(..)` instead.

```rust
# use toxi::prelude::*;
let res = http::Response::builder()
    .status(StatusCode::FOUND)
    .header(http::header::LOCATION, "/login")
    .body(Body::empty())
    .unwrap();
let res = Response::new(res);
assert_eq!(res.status(), StatusCode::FOUND);
```

## The server

`Server::listen` and `Server::bind` take anything that names an address: a
string, a port, a tuple or a `SocketAddr`. A string goes straight in, and the
`"..".parse().unwrap()` that used to sit there no longer compiles, because
there is nothing left to tell `parse` which type to produce.

```rust,no_run
# use toxi::prelude::*;
# async fn hello(_req: Request) -> Result<Response> { Ok(Response::text("hi")) }
# #[tokio::main]
# async fn main() -> Result<()> {
let mut router = Router::new();
router.get("/", hello);
Server::new(router)
    .with_cors(CorsConfig::permissive())
    .max_connections(10_000)
    .listen("127.0.0.1:3000")
    .await
# }
```

CORS lives on the server, as above. `Router::with_cors` is gone; it set a
field nothing read. On `Server` and `SecureServer` the headers also reach error
responses.

CORS now matches the request's `Origin` against `allowed_origins`: a listed
origin is echoed back with `Vary: Origin`, any other origin gets no CORS
headers. With `credentials()` the origin is never `*`, and `allow_origin` with
a real origin drops the `*` that `permissive()` starts with.

`max_connections` is the cap for the whole process, shared by every worker,
not a figure per worker. Unset, it comes from the descriptor limit, which the
server raises toward its hard limit at startup.

`Server::listen_h3` is deprecated. Run `SecureServer::listen` on TCP beside
`Http3Server::listen` on UDP, which also reaches the body limit and the rest of
`SecureServer`'s settings.

A handler that takes extractors cannot also take the raw `Request`. Whatever it
wanted off the request goes through an extractor of its own:

```rust
# use toxi::prelude::*;
struct ApiVersion(u64);

impl FromRequest for ApiVersion {
    async fn from_request(req: &mut Request) -> Result<Self> {
        let v = req
            .headers()
            .get("x-api-version")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.parse().ok())
            .unwrap_or(1);
        Ok(ApiVersion(v))
    }
}

async fn users(Query(_q): Query<serde_json::Value>, ApiVersion(v): ApiVersion) -> Result<Response> {
    Ok(Response::json(serde_json::json!({ "version": v })))
}
# let mut router = Router::new();
# router.get("/users", users);
```

## `Result<T>` takes an error parameter

`Result<T>` is now `Result<T, E = Error>`. `Result<Response>` reads exactly as
before. The parameter is there so the alias stops shadowing
`std::result::Result` for anything else in the same module.

One consequence: a handler written as a closure or async block with no declared
return type and a bare `Ok(..)` no longer infers its error type.

```rust,ignore
// 3.x, the error type no longer infers
|| async { Ok(Response::text("hi")) }
```

```rust
# use toxi::prelude::*;
let mut router = Router::new();
router.get("/", |_req: Request| async { Ok::<_, toxi::Error>(Response::text("hi")) });
```

A named `async fn` with a declared return type is unaffected.

## Authorization checks return `Granted`

`RequireRole::check` and `RequirePermission::check` return `Granted` rather than
`bool`. A `#[must_use]` on `ToxiResult<bool>` stops applying the moment `?`
unwraps it, so `guard.check(&req).await?;` compiles and throws the answer away.
`Granted` carries the attribute past the `?`.

```rust,no_run
# use toxi::prelude::*;
# use toxi_auth::RequireRole;
# async fn demo(guard: RequireRole, req: Request) -> Result<()> {
// refuses the request
guard.require(&req).await?;

// or inspect it
if guard.check(&req).await?.granted() {
    // ...
}
# Ok(())
# }
```

Two more in this area: an API key in the query string is refused unless you set
`allow_query_param()`, and sessions written by 3.x stop resolving because the
key is hashed. `RedisSessionStore::with_legacy_lookup` reads the old ones once
so a deploy does not log everybody out.

Password reset and email verification tokens are stored as their SHA-256, the
way sessions and API keys are. The string `create_token` returns is the only
usable copy, so mail it and drop it. Column widths do not change.

Two-factor secrets are encrypted at rest under a key the application holds.
`two_factor::enable` and `two_factor::get_secret` take a `&TotpCipher`, and
`users.two_factor_secret` wants `VARCHAR(96)`. A column that will not decrypt
under the key is an error, not "two-factor is off". A code cannot be used twice
within its step.

```rust,no_run
# use toxi_auth::{two_factor, TotpCipher};
# async fn demo(db: &dyn toxi_db::Database, user_id: i64) -> Result<(), Box<dyn std::error::Error>> {
let cipher = TotpCipher::from_hex(&std::env::var("TOTP_KEY")?)?;
let secret = two_factor::generate_secret();
two_factor::enable(db, user_id, &secret, &cipher).await?;

let stored = two_factor::get_secret(db, user_id, &cipher).await?;
assert_eq!(stored.as_deref(), Some(secret.as_str()));
# Ok(())
# }
```

## The query builder can fail

`QueryBuilder::build()` returns `Result<String, OrmError>`, and refuses an empty
select list rather than emitting `SELECT  FROM users`.

```rust
# use toxi_db::{OrmError, QueryBuilder};
# fn demo() -> Result<(), OrmError> {
let sql = QueryBuilder::new("users")
    .select(&["id", "email"])
    .where_eq("status", "active")
    .build()?;
# Ok(())
# }
# demo().unwrap();
```

Also in the ORM: the default `Model::restore` returns an error instead of
running SQL that matches nothing and reporting success, `filter_in(col, [])`
emits `1 = 0`, and `Pagination::from_page` clamps `per_page` to 1000.

## Request ids are typed

The request id lands in `http::Extensions` as `RequestId`, not as a bare
`String`. Extensions are keyed by type, so a `String` in there collided with
every other `String` any other layer put in.

```rust
# use toxi::prelude::*;
# use toxi_middleware::RequestId;
# fn demo(req: &Request) {
let id = req.extensions().get::<RequestId>();
# }
```

## WebSocket subscriptions

`WebSocketConnection::new` returns `(Self, Subscription)` where it returned
`(Self, broadcast::Receiver<Message>)`. `Subscription::into_inner()` hands the
receiver back.

`PubSub::publish` and `Channel::publish` refuse an event whose `channel` is not
the channel it is published to, with the new `RealtimeError::ChannelMismatch`.
An exhaustive `match` on `RealtimeError` needs an arm for it.
`WebSocketManager::send_to_user` now reaches every live connection a user has
and prunes dead ones.

## Plugins

Loading runs native code, so it is `unsafe` and no longer `async`. Loading a
directory reports what failed instead of stopping at the first bad library:

```rust,ignore
// 3.x
let count = manager.load_plugins_from_directory("plugins").await?;

// 4.0
let report = unsafe { manager.load_plugins_from_directory("plugins")? };
for failure in &report.failures {
    eprintln!("skipped {}: {}", failure.path.display(), failure.error);
}
let count = report.registered.len();
```

`PluginLoader::load_from_directory` returns a `DirectoryLoad` with `plugins`
and `failures`. Hooks run in registration order, `on_load` runs once per
plugin, and a `Transform` result is passed on to the next plugin.

## Security helpers refuse bad input

`AesKey::from_bytes` rejects an all-zero key, `secure_token` panics below 16
bytes, `random_range` panics on an empty range and `try_random_range(n, n)` is
an error. `sanitize_html` and `strip_tags` are stricter.

## Jobs and queue backends

`Job::name` is an associated function. A worker maps a stored name back to a
type before it has an instance to ask, so an override drops the `&self`:

```rust
# use serde::{Deserialize, Serialize};
# use toxi_queue::{Job, JobResult};
#[derive(Serialize, Deserialize)]
struct SendEmail { to: String }

#[async_trait::async_trait]
impl Job for SendEmail {
    async fn perform(&self) -> JobResult { Ok(()) }
    fn name() -> &'static str { "send_email" }
}
```

`JobWrapper::with_cron` returns a `Result`, and an expression that will not
parse is `QueueError::InvalidCron` where you wrote it, rather than a job that
quietly runs once:

```rust
# use serde::{Deserialize, Serialize};
# use toxi_queue::{Job, JobResult};
# use toxi_queue::job::JobWrapper;
# #[derive(Serialize, Deserialize)]
# struct Nightly;
# #[async_trait::async_trait]
# impl Job for Nightly { async fn perform(&self) -> JobResult { Ok(()) } }
# fn demo() -> toxi_queue::Result<()> {
let job = JobWrapper::new(&Nightly)?.with_cron("0 30 2 * * *".to_string())?;
assert!(JobWrapper::new(&Nightly)?.with_cron("every tuesday".to_string()).is_err());
# let _ = job;
# Ok(())
# }
# demo().unwrap();
```

The expression has six fields, seconds first. A five field crontab line is
refused.

A backend written outside the crate has two new obligations. `reclaim` is a
required method rather than one with a default, because a default returning
`Ok(0)` is the silent job loss the method exists to remove. `fail` returns a
`Failure` (`Requeued`, `DeadLettered` or `Unknown`), because only the backend
knows whether the job went round again or into the dead letter queue.

A Redis queue from an earlier version is a list under the queue's name, and 4.0
uses a sorted set there with payloads in a hash beside it. Drain the old queue
before deploying, or move the jobs across.

## Protocol strictness

On HTTP/1.1 these are now refused with 400: `CONNECT`, `TRACE` with a body, `*`
as a target for anything but `OPTIONS`, a chunk size with a leading `+` or
whitespace, an over-long chunk extension, and trailers past 8 KiB. An oversized
`Content-Length` gets 413 before `100 Continue` is sent.

## Environment

An unset `TOXI_ENV` means production. The debug error page, which carries the
internal error, is served only when `TOXI_ENV=development`, which `toxi dev`
sets for you.

## The exhaustive list

This guide covers what most applications hit. The complete table, every
signature that changed and every behaviour that changed with it, is
[BREAKING-4.0.0.md](https://github.com/toxi-rs/toxi/blob/main/BREAKING-4.0.0.md)
in the facade repository. Each crate's own CHANGELOG carries the reasoning
and the measurements behind its entries.

## Smaller things

- `RealtimeError::SendError` is gone: publishing to a channel nobody is
  subscribed to is not an error. A `match` arm for it comes out.
- `RealtimeError::ChannelNotFound` is gone too. Nothing returned it: channels
  are created on first use. Delete arms that name it.
- `MetricsRegistry::decrement_concurrent` returns `bool`, `false` when there
  was nothing to take away. The gauge never goes below zero, and calling it as
  a statement still works.

- `CacheStats` carries an `evictions` count, so a value built field by field
  needs the extra field.
- toxi-testing no longer depends on toxi-db, so a test build stops compiling the
  Postgres, MySQL and SQLite drivers it never used.
- `AuthLayer`, `SessionLayer`, `RequestIdLayer` and `SecurityHeadersLayer` turn
  an error from below into a response, so error responses carry the request
  id, the security headers and a refreshed session cookie. A layer above them
  sees a 401 or 5xx response where it used to see an `Err`.
