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

Three splits worth knowing if you are trimming rather than using `full`:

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

```rust
// before
use toxi::prelude::*;
async fn create(Body(payload): Body<NewUser>) -> Result<Response> { ... }

// after
async fn create(RawBody(payload): RawBody<NewUser>) -> Result<Response> { ... }
```

## `Result<T>` takes an error parameter

`Result<T>` is now `Result<T, E = Error>`. `Result<Response>` reads exactly as
before. The parameter is there so the alias stops shadowing
`std::result::Result` for anything else in the same module.

One consequence: a handler written as a closure or async block with no declared
return type and a bare `Ok(..)` no longer infers its error type.

```rust
// before
|| async { Ok(Response::text("hi")) }

// after
|| async { Ok::<_, toxi::Error>(Response::text("hi")) }
```

A named `async fn` with a declared return type is unaffected.

## Authorization checks return `Granted`

`RequireRole::check` and `RequirePermission::check` return `Granted` rather than
`bool`. A `#[must_use]` on `ToxiResult<bool>` stops applying the moment `?`
unwraps it, so `guard.check(&req).await?;` compiles and throws the answer away.
`Granted` carries the attribute past the `?`.

```rust
// refuses the request
guard.require(&req).await?;

// or inspect it
if guard.check(&req).await?.is_granted() { ... }
```

Two more in this area: an API key in the query string is refused unless you set
`allow_query_param()`, and sessions written by 3.x stop resolving because the
key is hashed. `RedisSessionStore::with_legacy_lookup` reads the old ones once
so a deploy does not log everybody out.

## The query builder can fail

`QueryBuilder::build()` returns `Result<String, OrmError>`, and refuses an empty
select list rather than emitting `SELECT  FROM users`.

```rust
let sql = QueryBuilder::new("users")
    .select(&["id", "email"])
    .where_eq("status", "active")
    .build()?;
```

Also in the ORM: the default `Model::restore` returns an error instead of
running SQL that matches nothing and reporting success, `filter_in(col, [])`
emits `1 = 0`, and `Pagination::from_page` clamps `per_page` to 1000.

## Request ids are typed

The request id lands in `http::Extensions` as `RequestId`, not as a bare
`String`. Extensions are keyed by type, so a `String` in there collided with
every other `String` any other layer put in.

```rust
let id = req.extensions().get::<RequestId>();
```

## WebSocket subscriptions

`WebSocketConnection::new` returns `(Self, Subscription)` where it returned
`(Self, broadcast::Receiver<Message>)`. `Subscription::into_inner()` hands the
receiver back.

## Security helpers refuse bad input

`AesKey::from_bytes` rejects an all-zero key, `secure_token` panics below 16
bytes, `random_range` panics on an empty range and `try_random_range(n, n)` is
an error. `sanitize_html` and `strip_tags` are stricter.

## Queue backends implement `reclaim`

`reclaim` is a required method on `QueueBackend` rather than one with a default,
because a default returning `Ok(0)` is the silent job loss the method exists to
remove. A backend written outside the crate has to say what it does.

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

- `CacheStats` carries an `evictions` count, so a value built field by field
  needs the extra field.
- toxi-testing no longer depends on toxi-db, so a test build stops compiling the
  Postgres, MySQL and SQLite drivers it never used.
