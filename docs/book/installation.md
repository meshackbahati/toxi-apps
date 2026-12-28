# Installation

This chapter covers how to install Toxi and set up your development environment.

## Prerequisites

Before installing Toxi, you'll need:

- Rust 1.75 or higher
- Cargo (comes with Rust)
- Git

You can install Rust using rustup:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

## Installing the Toxi CLI

Install the `toxi-cli` package. It provides the `toxi` executable:

```bash
# Install from a checkout of the framework repository (recommended for development)
cargo install --path toxi-cli

# Or install from crates.io
cargo install toxi-cli

# Or pin a version
cargo install toxi-cli --version 4.0.0
```

## Creating Your First Project

Once you have the CLI installed, create a new project:

```bash
toxi new my-app --type api
cd my-app
toxi --version
```

This will create a new Toxi project with a basic structure and all necessary dependencies. Leave out `--type` and the CLI asks, in a terminal, which of `fullstack`, `api`, `microservice`, `serverless` or `bare` you want.

## Manual Installation

If you prefer to add Toxi to an existing project manually, add it to your `Cargo.toml`:

```toml
[dependencies]
toxi = { version = "4", default-features = false, features = ["database", "auth"] }
tokio = { version = "1.0", features = ["full"] }
serde = { version = "1.0", features = ["derive"] }
```

Enable only the features you import. Core routing, middleware and config are
always included. Note that `features` adds to the defaults, so write
`default-features = false` to skip the rest (the defaults are `database`,
`auth`, `templates` and `utils`). `full` turns on everything except `http3`
and `grpc`, but compiles much slower (it pulls the AWS SDK and juniper).

## Development Dependencies

For testing and development, you may also want to add:

```toml
[dev-dependencies]
toxi-testing = "4"
tokio-test = "0.4"
```

## Verifying Installation

To verify your installation, create a simple test file:

```rust,no_run
use toxi::prelude::*;

async fn hello(_req: Request) -> Result<Response> {
    Ok(Response::text("Hello, Toxi!"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Application::new(Config::load().unwrap_or_default());
    app.router_mut().get("/", hello);
    app.run().await
    // Alternative: Router::new(), router.get(...), Server::new(router).listen("127.0.0.1:3000")
}
```

Run this with:

```bash
cargo run
```

You should see your server running on http://127.0.0.1:3000 (the default when there is no `toxi.toml`, `SERVER_HOST` or `PORT`).

## Troubleshooting

If you encounter issues:

1. Ensure you have the latest version of Rust installed
2. Make sure your Cargo is up to date
3. Check that you have all required build tools for your platform
4. Verify that you're using the correct features for your use case

Common features include:
- `full`: Everything below except `http3` and `grpc`
- `minimal`: Nothing extra (core routing, middleware, config)
- `database`: Database ORM capabilities
- `auth`: Authentication and authorization
- `queue`: Background job processing
- `cache`: Caching capabilities
- `realtime`: WebSocket and SSE support
- `templates`: Server-side template rendering
- `mail`: Email sending capabilities
- `storage`: File storage on local disk (`storage-s3` adds S3)
- `graphql`: GraphQL support
- `plugin`: Plugin system support
- `openapi`: OpenAPI spec generation
- `security`: Crypto and hashing
- `utils`: String and date helpers
- `ws`, `multipart`, `client`: WebSocket frames, `multipart/form-data` uploads, outbound HTTP
- `grpc`: gRPC services and clients (off unless asked)
- `http3`: QUIC/HTTP3 server (slow to compile, off unless asked)
