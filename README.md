# toxi-apps

<div align="center">

<img src="docs/logo/toxi.svg" width="200" alt="Toxi Logo">

Working applications built with the [Toxi](https://github.com/toxi-rs/toxi)
web framework, plus the framework documentation hub.

[![Rust](https://img.shields.io/badge/rust-1.94%2B-orange.svg)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

</div>

---

## Applications

| Group | App | Guide |
| ----- | --- | ----- |
| fullstack | [taskboard](apps/fullstack/taskboard): tasks with auth, sqlite, uploads, events, templates, OpenAPI | [GUIDE.md](apps/fullstack/taskboard/GUIDE.md) |
| fullstack | [pulse](apps/fullstack/pulse): request metrics dashboard plus Prometheus | [GUIDE.md](apps/fullstack/pulse/GUIDE.md) |
| fullstack | [pastebin](apps/fullstack/pastebin): sanitized pastes with rendered preview | [GUIDE.md](apps/fullstack/pastebin/GUIDE.md) |
| fullstack | [blog](apps/fullstack/blog): rendered posts with auth-gated writing | [GUIDE.md](apps/fullstack/blog/GUIDE.md) |
| fullstack | [boardwalk](apps/fullstack/boardwalk): shared note board, WebSocket, uploads, h2/TLS/h3 ([live](https://boardwalk.rust-toxi.dev)) | [GUIDE.md](apps/fullstack/boardwalk/GUIDE.md) |
| api | [registry](apps/api/registry): authors and books through Model derive | [GUIDE.md](apps/api/registry/GUIDE.md) |
| api | [todo](apps/api/todo): todos over REST plus live GraphQL playground | [GUIDE.md](apps/api/todo/GUIDE.md) |
| api | [hooks](apps/api/hooks): in-process plugin pipeline demo | [GUIDE.md](apps/api/hooks/GUIDE.md) |
| api | [notifier](apps/api/notifier): queued welcome emails over SMTP | [GUIDE.md](apps/api/notifier/GUIDE.md) |
| api | [shortlink](apps/api/shortlink): cache-first redirects, rate limits, stats | [GUIDE.md](apps/api/shortlink/GUIDE.md) |
| api | [hopper](apps/api/hopper): Postgres job queue, retries, dead letters, live progress over SSE ([live](https://hopper.rust-toxi.dev)) | [GUIDE.md](apps/api/hopper/GUIDE.md) |
| serverless | [echo](apps/serverless/echo): stateless webhook plus warmth probe | [GUIDE.md](apps/serverless/echo/GUIDE.md) |

Every app depends on the published crates, follows the modular
`routes / models / services` layout, and keeps each file under 500 lines.
Each app ships its own guide with run, test, structure, and deploy notes.

## Framework crates

All crates live in the [`toxi-rs`](https://github.com/toxi-rs)
organization, one repo per crate: `toxi`, `toxi-core`, `toxi-cli`,
`toxi-auth`, `toxi-cache`, `toxi-config`, `toxi-db`, `toxi-graphql`,
`toxi-middleware`, `toxi-openapi`, `toxi-plugin`, `toxi-queue`,
`toxi-realtime`, `toxi-security`, `toxi-storage`, `toxi-template`,
`toxi-testing`, `toxi-utils`, `toxi-macros`, `toxi-mail`.

```toml
[dependencies]
toxi = "4"
tokio = { version = "1", features = ["full"] }
```

## Documentation

- [`docs/`](docs): framework guides: getting started, core concepts,
  authentication, database, middleware, deployment, migrations.
- [`examples/`](examples): single-file code samples.

## Run an app

```bash
cd apps/fullstack/taskboard
cargo run
```

The 4 series is not on crates.io yet, so until it is, point the toxi
dependencies at the repositories. A `.cargo/config.toml` beside the app's
manifest does it without touching the manifest itself:

```toml
[patch.crates-io]
toxi = { git = "https://github.com/toxi-rs/toxi", branch = "main" }
toxi-core = { git = "https://github.com/toxi-rs/toxi-core", branch = "main" }
toxi-config = { git = "https://github.com/toxi-rs/toxi-config", branch = "main" }
```

Add a line for every other `toxi-*` the app depends on. Once 4.0.0 is
published the file comes out and `cargo run` is the whole story again.
