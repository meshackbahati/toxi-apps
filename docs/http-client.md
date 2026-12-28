# The HTTP client

The server half of a service is usually the client half of another one.
`toxi::client` is that half: pooled, keep-alive, on the same hyper the
server runs on and with the same `Body` type, so a proxy hands a body
through without copying it.

```toml
[dependencies]
toxi = { version = "4", features = ["client"] }
# or on the crate directly
toxi-core = { version = "4", features = ["client"] }
```

A default build without the feature is byte for byte what it was, so a
function or a small service pays nothing for the client existing.

## Making a request

```rust,no_run
use toxi_core::client::Client;
# #[derive(serde::Deserialize)] struct User { id: u64 }
# async fn demo(token: String) -> toxi_core::Result<()> {

let client = Client::new()?;

let user: User = client
    .get("https://api.example.com/users/1")
    .bearer(&token)
    .send()
    .await?
    .error_for_status()?
    .json()
    .await?;
# Ok(()) }
```

`get`, `head`, `post`, `put`, `patch`, `delete` and `request` all return a
builder. On the builder: `header`, `headers`, `bearer`, `body`, `json`,
`stream`, `timeout` and `no_timeout`.

On the response: `status`, `headers`, `version`, `url`, `error_for_status`,
then one of `bytes`, `text`, `json`, `into_body`, `into_parts` or
`into_inner`. `time_left` says what remains of the deadline, which is worth
checking before starting something slow with the result.

Build a client once and share it. Each one owns a connection pool, and a
client per request throws the pool away every time.

## Deadlines are on by default

`Client::new()` has a thirty second timeout and a five second connect
timeout. A request is never left running
forever because nobody set one, which is the usual way a thread pool fills
up at three in the morning.

Override per client or per request:

```rust,no_run
# use std::time::Duration;
# use toxi_core::client::Client;
# async fn demo(url: &str) -> toxi_core::Result<()> {
let client = Client::builder()
    .timeout(Duration::from_secs(5))
    .connect_timeout(Duration::from_secs(2))
    .build()?;

let slow = client.get(url).timeout(Duration::from_secs(60)).send().await?;
# Ok(()) }
```

`no_default_timeout` on the builder and `no_timeout` on a request remove it
deliberately, which is the only way it goes away.

**The deadline propagates.** A request made inside a handler that is itself
under a deadline carries what is left of it, so a timeout at the edge
reaches the service three hops in rather than leaving it working on an
answer nobody is waiting for. That works across a plain HTTP hop into a
gRPC call as well. `no_deadline_propagation` turns it off.

The W3C `traceparent` travels the same way, and `no_trace_propagation`
turns that off.

## Retry

Off unless asked, because a retry of a non-idempotent request is a second
side effect:

```rust
# use std::time::Duration;
# use toxi_core::client::{Client, RetryPolicy};
# use toxi_core::StatusCode;
# fn main() -> toxi_core::Result<()> {
let client = Client::builder()
    .retry(
        RetryPolicy::new()
            .max_retries(3)
            .base_delay(Duration::from_millis(50))
            .max_backoff(Duration::from_secs(2))
            .on_status(&[StatusCode::SERVICE_UNAVAILABLE])
            .budget(0.1),
    )
    .build()?;
# Ok(()) }
```

`budget` caps retries as a fraction of total requests, so a struggling
dependency does not get a traffic multiplier on top of its problem.
`on_connect_timeout` and `on_non_idempotent` widen what is eligible, and
both are opt-in for the reason above.

## Circuit breaker

```rust
# use std::sync::Arc;
# use toxi_core::client::{CircuitBreaker, Client};
# fn main() -> toxi_core::Result<()> {
let breaker = Arc::new(CircuitBreaker::with_defaults());
let client = Client::builder().circuit_breaker(breaker.clone()).build()?;
# Ok(()) }
```

State is per host, so one failing dependency does not trip calls to the
others. `breaker.state(host)` reads it and `breaker.refused()` counts what
was turned away without a call being made.

## TLS

HTTPS works out of the box against the public roots. For a private CA or
client certificates, hand it a `ClientTls`:

```rust,no_run
# use toxi_core::client::{Client, ClientTls};
# fn main() -> toxi_core::Result<()> {
let tls = ClientTls::new().private_roots_only().root_ca_pem("ca.pem")?;
let client = Client::builder().tls(tls).build()?;
# Ok(()) }
```

`client_auth_pem(cert, key)` on `ClientTls` adds a client certificate.

`no_tls` is there for a client that should only ever speak cleartext.
`http2_prior_knowledge` skips negotiation for an h2c peer you already know.

## Proxying a body through

The client and the server share one `Body` type, which is what makes this
cheap:

```rust,no_run
# use toxi_core::client::Client;
# use toxi_core::{Request, Response, Result};
async fn proxy(req: Request) -> Result<Response> {
#   let client = Client::new()?;
#   let target = String::from("http://upstream.internal/");
    let upstream = client
        .request(req.method().clone(), &target)
        .headers(req.headers())
        .stream(req.into_body())
        .send()
        .await?;

    Ok(Response::stream("application/octet-stream", upstream.into_body()))
}
```

Nothing is collected in the middle. The bytes move from one socket to the
other as they arrive, which is 22% less resident memory on pass-through
than buffering, and means an upload larger than memory still works.

`into_bounded_body` is there when you want the response body held to the
request's body limit instead.

## Performance

Measured against reqwest on the same box, same workload:

| concurrency | toxi | reqwest |
|---|---|---|
| 32 | 266,865 rps, 8.8 MB | 167,579 rps, 9.6 MB |
| 128 | 318,776 rps, 13.7 MB | 194,670 rps, 15.2 MB |

Less resident memory at every level as well as more throughput. The
reasons are unglamorous: one hyper rather than two in the dependency graph,
no second body type to convert through, and a pool that is shared with the
server's.
