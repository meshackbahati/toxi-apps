# Serverless

The same handlers serve a long-running server and an AWS Lambda function.
There is no separate handler signature and no adapter layer in your code:
the router you already built is what the function runs.

```toml
[dependencies]
toxi = { version = "4", features = ["lambda"] }
# or on the crate directly
toxi-core = { version = "4", features = ["lambda"] }
```

## How it works

A function on `provided.al2023` is a custom runtime. The sandbox sets
`AWS_LAMBDA_RUNTIME_API` and expects the process to poll it for work.
`toxi_core::serverless::serve` does that polling with your router.

Nothing in the serverless path starts an accept loop or a worker thread.
One invocation runs at a time inside a sandbox, so a second runtime would
only cost memory you are billed for.

## One binary, both ways

```rust,ignore
// Needs the `lambda` feature, which the docs build leaves off.
use toxi_core::{serverless, Application, Request, Response, Result};
use toxi_config::Config;
# async fn hello(_req: Request) -> Result<Response> { Ok(Response::text("hi")) }

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::load().map_err(|e| toxi_core::Error::InternalServerError(e.to_string()))?;
    let mut app = Application::new(config);
    app.router_mut().get("/hello", hello);

    if serverless::in_lambda() {
        serverless::serve(app.into_router()).await
    } else {
        app.run().await
    }
}
```

`in_lambda()` is just the presence of `AWS_LAMBDA_RUNTIME_API`, which is
the check `toxi dev` wants: the same binary runs locally as an ordinary
server and in the sandbox as a function.

`toxi new <name> --type serverless` scaffolds this. A `Router` is itself
the service `serve` wants, so `serve(router)` works without an
`Application` too.

## Payload formats

The three HTTP shapes are detected from the event, so one function works
behind any of them without configuration:

- API Gateway HTTP API, payload format 2.0. Function URLs use this too.
- API Gateway REST API, payload format 1.0.
- Application Load Balancer target groups.

The event becomes an ordinary `Request`, your handler answers with an
ordinary `Response`, and it is encoded back into whichever shape arrived.

A handler that returns an error becomes an HTTP response, not a function
error. An HTTP caller wants a status code, and retrying a 404 helps nobody.

## Events that are not HTTP

A queue, a schedule or a bus carries no HTTP at all. Use `serve_events`:

```rust,ignore
// Needs the `lambda` feature, which the docs build leaves off.
# use toxi_core::serverless;
# async fn process(_r: &serde_json::Value) -> toxi_core::Result<()> { Ok(()) }
# async fn demo() -> toxi_core::Result<()> {
serverless::serve_events(|event: serde_json::Value| async move {
    let records = event["Records"].as_array().cloned().unwrap_or_default();
    for record in &records {
        process(record).await.map_err(|e| e.to_string())?;
    }
    Ok(serde_json::json!({ "processed": records.len() }))
})
.await
# }
```

The difference that matters: here a handler returning `Err` **is** a
function error. The trigger should see it and decide about a retry, which
is the opposite of what an HTTP caller wants.

## What the invocation tells you

Each invocation carries its request id, the deadline the sandbox set, the
invoked ARN and the X-Ray trace id. The runtime reads all four into a
`serverless::Invocation` for its own bookkeeping, but handlers are not
handed it: what reaches your code is the trace id, set as
`_X_AMZN_TRACE_ID` in the environment for each invocation, which is where
the X-Ray SDKs look for it.

## Build and deploy

The runtime looks for a `bootstrap` executable:

```dockerfile
FROM public.ecr.aws/lambda/provided:al2023
COPY target/x86_64-unknown-linux-musl/release/my-function ${LAMBDA_RUNTIME_DIR}/bootstrap
CMD [ "bootstrap" ]
```

A musl build keeps the image small and avoids a glibc version mismatch with
the base image. `toxi-cli` ships a static musl binary for the same reason.

Test locally with the AWS Lambda Runtime Interface Emulator, which speaks
the same runtime API, so `in_lambda()` is true and the real path runs.

## Cold start

The serverless path exists partly because the general one is wrong for a
function: there is no accept loop to spin up and no pool to warm. A
function built this way initialises in about 1.2 ms with a 2.24 MB resident
footprint. Keep it that way by not pulling in features the function does
not use: `default-features = false` plus the handful you need will cost far
less than `full`.
