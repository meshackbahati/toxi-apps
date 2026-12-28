# Migrating from Oxidite 2.x to Toxi

Oxidite has been renamed to **Toxi**. This guide covers the changes you need to make to migrate an existing Oxidite 2.x project to Toxi. It lands you on the 4 series; for the API changes between Toxi 3.x and 4.0 see [Upgrading to 4.0](book/upgrading-to-4.md).

## Dependency changes

Replace all `oxidite-*` crate dependencies with their `toxi-*` equivalents:

```toml
# Before (Cargo.toml)
[dependencies]
oxidite = "2.3"
oxidite-core = "2.3"
oxidite-cli = "2.3"
oxidite-db = "2.3"
oxidite-auth = "2.3"

# After
[dependencies]
toxi = "4.0"
toxi-core = "4.0"
toxi-cli = "4.0"
toxi-db = "4.0"
toxi-auth = "4.0"
```

## Import paths

Replace `oxidite::` with `toxi::` in all `use` statements:

```rust,ignore
// Oxidite 2.x code, shown for comparison.
use oxidite::prelude::*;
use oxidite::oxidite_core::Response;
```

```rust
// After
use toxi::prelude::*;
use toxi::core::Response; // or just toxi::Response
```

## Crate names

| Old (Oxidite) | New (Toxi) |
|---|---|
| `oxidite` | `toxi` |
| `oxidite-core` | `toxi-core` |
| `oxidite-cli` | `toxi-cli` |
| `oxidite-db` | `toxi-db` |
| `oxidite-auth` | `toxi-auth` |
| `oxidite-realtime` | `toxi-realtime` |
| `oxidite-middleware` | `toxi-middleware` |
| `oxidite-config` | `toxi-config` |
| `oxidite-cache` | `toxi-cache` |
| `oxidite-queue` | `toxi-queue` |
| `oxidite-template` | `toxi-template` |
| `oxidite-mail` | `toxi-mail` |
| `oxidite-storage` | `toxi-storage` |
| `oxidite-security` | `toxi-security` |
| `oxidite-utils` | `toxi-utils` |
| `oxidite-openapi` | `toxi-openapi` |
| `oxidite-graphql` | `toxi-graphql` |
| `oxidite-testing` | `toxi-testing` |
| `oxidite-plugin` | `toxi-plugin` |
| `oxidite-macros` | `toxi-macros` |

## Environment variables

`OXIDITE_ENV` becomes `TOXI_ENV`. The other settings are read from unprefixed variables:

| Before | After |
|---|---|
| `OXIDITE_ENV` | `TOXI_ENV` (unset means production) |
| `OXIDITE_DATABASE_URL` | `DATABASE_URL` |
| `OXIDITE_JWT_SECRET` | `JWT_SECRET` |
| `OXIDITE_REDIS_URL` | `REDIS_URL` |
| `OXIDITE_STORAGE_BACKEND` | none; pick the storage backend in code |
| `OXIDITE_LOG_LEVEL` | none; the logger you install reads its own variable, such as `RUST_LOG` |
| `OXIDITE_CONFIG` | none; `Config::load_from(path)` reads a file other than `toxi.toml` |

## Config files

Rename `oxidite.toml` to `toxi.toml` in your project root. The internal structure is unchanged.

## CLI usage

Replace `oxidite` with `toxi` when using the CLI:

```bash
# Before
oxidite new my-app
oxidite generate model User
oxidite migrate

# After
toxi new my-app
toxi generate model User
toxi migrate
```

The installed binary is now `toxi`. Install it with:

```bash
cargo install toxi-cli --version 4.0
```

## Version

Update your version references from `2.x` to `4.0`:

```toml
[dependencies]
toxi = "4.0"
```

## What hasn't changed

- The rename itself changed no APIs: routing, handlers, extractors, middleware and ORM operations kept their 2.x shape. Later releases did change them; see [Upgrading to 4.0](book/upgrading-to-4.md).
- `TemplateContext`, `Application`, `Router`, `Request`, `Response`, and other core types work identically.
- The CLI commands (`new`, `generate`, `migrate`, `dev`, `build`) have the same flags and behaviour.
- The config file format (`toxi.toml`) is the same as the old `oxidite.toml`.

## Need help?

Open an issue at [github.com/meshackbahati/toxi](https://github.com/meshackbahati/toxi).
