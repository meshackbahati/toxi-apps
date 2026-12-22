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
router.post(path, grpc::unary_ctx(move |ctx, req: Request| {
    let downstream = downstream.clone();
    async move {
        // traceparent and the remaining deadline both travel with this
        downstream.unary_with(NEXT, &msg, &ctx.outgoing()).await
    }
}));
```

On the HTTP side, `extract::Trace` gives a handler the context when it wants
it. It is built on demand rather than attached to every request, so a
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

Toxi includes a high-performance, atomic-backed telemetry system for tracking application performance metrics. It captures request counters, active concurrent requests, latencies, and success/error status across all endpoints.

### Global Metrics Registry

The `GLOBAL_METRICS` registry (`toxi::utils::GLOBAL_METRICS`) is a concurrent, lock-free global registry that records real-time performance statistics:

```rust
use toxi::utils::GLOBAL_METRICS;

// Get the current number of concurrent active HTTP requests
let active_requests = GLOBAL_METRICS.concurrent_requests();
println!("Current concurrent active requests: {}", active_requests);

// Get a snapshot of all route statistics
// Returns: HashMap<String, (request_count, success_count, error_count, total_duration_ms)>
let metrics_snapshot = GLOBAL_METRICS.get_snapshot();
for (path, (reqs, successes, errors, duration)) in metrics_snapshot {
    let avg_latency = if reqs > 0 { duration / reqs } else { 0 };
    println!("Route [{}]: {} reqs, {} success, {} error, {}ms avg", path, reqs, successes, errors, avg_latency);
}
```

### Metrics Middleware Layer

To automatically track metrics for all incoming requests, register the `MetricsLayer` middleware from `toxi::middleware` in your router definition:

```rust
use toxi::core::Router;
use toxi::middleware::MetricsLayer;

let app = Router::new()
    // Register the advanced telemetry metrics middleware
    .layer(MetricsLayer)
    .route("/users", get(list_users));
```

## Practical Deployment Notes

- **Metrics Performance:** The metrics registry is designed using lock-free atomic registers (`AtomicU64`) and fine-grained concurrent maps, keeping processing latency below 1 microsecond.
- **Keep high-cardinality labels out of metric keys:** Map dynamic path parameters to templates (e.g. `/users/:id` rather than raw `/users/123`) to avoid registry key explosions.
- **Sample traces in high-throughput environments.**
- **Tie request IDs across logs and traces.**

