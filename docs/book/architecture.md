# Architecture

This chapter explains how Toxi is split across crates and how requests move through the system.

## Workspace Structure

- `toxi`: top-level facade and feature flags.
- `toxi-core`: router, request/response, server primitives.
- `toxi-middleware`: common cross-cutting layers.
- `toxi-db` + `toxi-macros`: ORM, derive macros, migrations.
- `toxi-auth`, `toxi-cache`, `toxi-queue`, `toxi-realtime`, `toxi-template`, `toxi-mail`, `toxi-storage`: batteries-included runtime capabilities.
- `toxi-config`: `toxi.toml`, `.env` and environment loading into one `Config`.
- `toxi-openapi`, `toxi-graphql`, `toxi-plugin`, `toxi-security`, `toxi-utils`: optional extras, each behind a feature of the same purpose.
- `toxi-testing`: drive a router or a whole service in tests without opening a port.
- `toxi-cli`: scaffolding, migration, and developer workflow tooling.

## Request Lifecycle

1. The server accepts an HTTP request in `toxi-core`.
2. Middleware stacked around the router with `ServiceBuilder` runs its pre-handler logic.
3. The router matches method and path (a miss is a 404, or a 405 when another method would match); layers added with `Router::layer` wrap the matched handler.
4. Extractors run in declaration order, then the handler executes.
5. Handler returns a response, or a `toxi::Error` that becomes one with the matching status.
6. Middleware chain runs post-handler logic.
7. The server adds CORS headers if `Server::with_cors` was set, and the response is serialized and returned to the client.

## Database Layer Design

Toxi ORM sits on top of `sqlx::Any`:

- `Database` trait abstracts pool/transaction execution.
- `Model` trait provides typed CRUD and validation hooks.
- `ModelQuery` offers builder ergonomics.
- Relationship helpers (`HasMany`, `HasOne`, `BelongsTo`) keep joins and loading explicit.
- Raw SQL remains first-class through `execute`/`query`/`query_one` for plain strings and `execute_sql`/`fetch_all_sql`/`fetch_one_sql` for bound queries built with `toxi::db::query`.

## Extension Strategy

Prefer adding capabilities in dedicated crates and surfacing stable public APIs through `toxi`.

This keeps compile times predictable and avoids making core crates monolithic.
