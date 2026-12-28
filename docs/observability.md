# Observability

Production services need structured logs, traces, and metrics.

## Logging

Use request-scoped IDs and structured JSON logs for correlation.

Recommended fields:

- request id
- route pattern
- HTTP method/status
- duration
- user id (if authenticated)

## Tracing

### Distributed traces

Toxi speaks W3C Trace Context. An inbound `traceparent` is parsed and kept;
when a caller sent none, one is minted. Either way the next hop is given
this hop's span id, so a request keeps one trace id across however many
services it touches.

It works over both transports. An HTTP call made with `toxi::client`
carries it, and so does a gRPC call made through `ctx.outgoing()`, which is
why a handler that calls onward should take the context:

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
# use std::sync::Arc;
# use toxi_core::grpc::{self, GrpcClient, GrpcContext};
# #[derive(Clone, PartialEq, prost::Message)] struct Msg { #[prost(string, tag = "1")] text: String }
# const NEXT: &str = "/shop.Next/Call";
# fn demo(router: &mut toxi_core::Router, path: &str, downstream: Arc<GrpcClient>) {
router.post(path, grpc::unary_ctx(move |ctx: GrpcContext, msg: Msg| {
    let downstream = downstream.clone();
    async move {
        // traceparent and the remaining deadline both travel with this
        downstream.unary_with::<_, Msg>(NEXT, &msg, &ctx.outgoing()).await
    }
}));
# }
```

On the HTTP side, `extract::Trace` gives a handler the context when it wants
it:

```rust
use toxi::extract::Trace;
use toxi::{Response, Result};

async fn handler(Trace(trace): Trace) -> Result<Response> {
    tracing::info!(trace_id = %trace.trace_id(), "handling");
    Ok(Response::ok())
}
# let _ = handler;
```

 It is built on demand rather than attached to every request, so a
handler that never asks pays nothing. `ClientBuilder::no_trace_propagation`
turns propagation off for a client that should not forward it.

This is a propagation layer, not an OpenTelemetry integration: about 150
lines and no extra dependency. Measured over 8 interleaved rounds of
128,000 calls at 32 concurrent, 48,081 calls a second against 47,812 with
it, inside a run-to-run spread of 40,800 to 55,300. It is not detectable in
throughput.

To export spans somewhere, read the trace id off the context and attach it
to whatever your logging or tracing backend already uses.

### What to instrument

- DB queries and transactions
- outbound HTTP and gRPC calls
- queue enqueue and dequeue
- websocket room operations

Use span boundaries around handlers and service-layer operations.

## Metrics

Toxi keeps a small in-process metrics registry: request counts, requests in
flight, total duration and success/error counts per path.

### Global Metrics Registry

`GLOBAL_METRICS` (`toxi::utils::GLOBAL_METRICS`) is the process-wide
registry. The counters are atomics; the per-path map sits behind a read-write
lock that is only taken for writing the first time a path is seen.

```rust
use toxi::utils::GLOBAL_METRICS;

// Get the current number of concurrent active HTTP requests
let active_requests = GLOBAL_METRICS.concurrent_requests();
println!("Current concurrent active requests: {}", active_requests);

// Get a snapshot of all route statistics
// HashMap<String, (request_count, success_count, error_count, total_duration_ms)>
let metrics_snapshot = GLOBAL_METRICS.get_snapshot();
for (path, (reqs, successes, errors, duration)) in metrics_snapshot {
    let avg_latency = if reqs > 0 { duration / reqs } else { 0 };
    println!("Route [{}]: {} reqs, {} success, {} error, {}ms avg", path, reqs, successes, errors, avg_latency);
}
```

### Metrics Middleware Layer

To record every request, wrap the router in `MetricsLayer` from
`toxi::middleware`:

```rust
use toxi::core::Router;
use toxi::middleware::{MetricsLayer, ServiceBuilder};
# use toxi::{Request, Response, Result};
# async fn list_users(_req: Request) -> Result<Response> { Ok(Response::ok()) }

let mut router = Router::new();
router.get("/users", list_users);

let service = ServiceBuilder::new()
    .layer(MetricsLayer)
    .service(router);
# let _ = service;
```

`toxi::utils::render_prometheus()` renders the registry in the Prometheus
text format, ready to serve from a `/metrics` route.

## Practical Deployment Notes

- **Watch metric key cardinality:** `MetricsLayer` keys on the raw request
  path, so `/users/123` and `/users/124` are two entries. On routes with ids
  in the path, record with your own key (the route pattern) through
  `GLOBAL_METRICS.record_request` instead.
- **Sample traces in high-throughput environments.**
- **Tie request IDs across logs and traces.**

