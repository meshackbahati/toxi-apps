# gRPC

gRPC runs on the same HTTP/2 server as everything else, over TLS or h2c.
There is no second runtime and no second listener: a gRPC method is a route
on the router you already have.

```toml
[dependencies]
toxi = { version = "4", features = ["grpc"] }
# or on the crate directly
toxi-core = { version = "4", features = ["grpc"] }
```

`grpc` is not in `full`, so ask for it by name. It brings `prost`, hyper's
client half and the Mozilla root set, because a service that serves gRPC is
usually calling one too.

## A unary method

Messages are `prost` types. A method is a POST route at
`/package.Service/Method`.

```rust
use toxi_core::grpc;

router.post(
    "/shop.Catalog/GetItem",
    grpc::unary(|req: GetItemRequest| async move {
        Ok(Item { sku: req.sku, n: 7 })
    }),
);
```

`grpc::unary` handles the framing, the status trailers and the content type.
A browser that GETs the path gets 415 rather than a confusing parse error.

When the handler has to call something itself, take the context:

```rust
router.post(
    "/shop.Orders/GetOrder",
    grpc::unary_ctx(move |ctx, req: OrderRequest| {
        let catalog = catalog.clone();
        async move {
            let item: Item = catalog
                .unary_with("/shop.Catalog/GetItem", &lookup, &ctx.outgoing())
                .await?;
            Ok(Order { item: Some(item) })
        }
    }),
);
```

`ctx.outgoing()` is the metadata for the next hop, deadline included. That
is the whole point of passing it: see [Deadlines](#deadlines).

## Streaming

Three more constructors, one per shape. All of them hand you a
`GrpcContext` first.

**Server streaming**, one request and many replies. Return a `Stream`:

```rust
router.post(
    "/shop.Catalog/Watch",
    grpc::server_stream(|_ctx, req: WatchRequest| {
        futures_util::stream::iter(
            (0..5).map(move |n| Ok(Item { sku: req.sku.clone(), n })),
        )
    }),
);
```

**Client streaming**, many requests and one reply. You get a
`GrpcStream<Req>` to pull from:

```rust
router.post(
    "/shop.Catalog/Bulk",
    grpc::client_stream(|_ctx, mut items: GrpcStream<Item>| async move {
        let mut total = 0;
        while let Some(item) = items.next().await {
            total += item?.n;
        }
        Ok(BulkReply { total })
    }),
);
```

`collect_all()` is there when you genuinely want the lot in memory.

**Bidirectional**, a stream in and a stream out:

```rust
router.post(
    "/shop.Catalog/Chat",
    grpc::bidi_stream(|_ctx, requests: GrpcStream<Msg>| {
        requests.map(|m| m.map(|m| Msg { text: m.text.to_uppercase() }))
    }),
);
```

A reply may be written before the request stream closes, so a bidi method
can answer as it goes rather than at the end.

Streaming is not only about shape. Reading 200,000 rows as one unary message
put the first row on the wire at 33.9 ms with a 34.5 MB peak. As a server
stream it was 0.49 ms and 7.6 MB. End to end the stream took longer, 250 ms
against 34 ms, because every row is its own frame. Stream when the consumer
wants to start early or the result does not fit in memory, not to make a
small call faster.

## The client

```rust
use toxi_core::grpc::GrpcClient;

let client = GrpcClient::new("https://catalog.internal:443")?;
let item: Item = client.unary("/shop.Catalog/GetItem", &request).await?;
```

`https://` trusts the public roots and fills in port 443. `http://` is h2c.
Only `h2` is offered in ALPN, so a peer that will not agree is refused at
the handshake rather than answering a POST whose trailers never arrive.

For a private CA or client certificates:

```rust
let client = GrpcClient::new("https://catalog.internal")?
    .with_tls(ClientTls::from_pem(ca_pem)?)?
    .server_name("catalog.internal")?;
```

The streaming halves mirror the server:

```rust
let mut stream = client.server_stream::<_, Item>("/shop.Catalog/Watch", &req).await?;
while let Some(item) = stream.next().await {
    println!("{:?}", item?);
}

let (sink, mut replies) = client.bidi::<Msg, Msg>("/shop.Catalog/Chat").await?;
sink.send(&Msg { text: "hello".into() }).await?;
sink.finish();
```

`timeout` sets the deadline for unary calls, `stream_timeout` for streaming
ones. A client built with `GrpcClient::new` has a default deadline; a call
is never left running forever because nobody set one.

## Deadlines

A caller's `grpc-timeout` is parsed into a real deadline, and a handler can
read what is left of it:

```rust
if ctx.expired() { /* ... */ }
let left = ctx.remaining();
```

The part worth knowing: **the deadline survives a hop through plain HTTP**.
An edge service with a 1500 ms budget that calls a gRPC service, which calls
another, propagates the remaining time all the way down. Without that, an
inner call keeps working on an answer nobody is waiting for.

Pass `ctx.outgoing()` into the next call and it is carried for you. That
same metadata carries the W3C `traceparent`, so a trace id survives the
chain too.

## Health

```rust
let health = HealthRegistry::new();
health.set_serving("shop.Catalog");

router.post("/grpc.health.v1.Health/Check", health.handler());
```

`set_not_serving` and `set_all_not_serving` are there for a drain. The
client side is `client.health_check("shop.Catalog")`.

## Server reflection

Reflection lets `grpcurl` and friends work with no `.proto` file in hand.
Build a descriptor set at compile time:

```sh
protoc --include_imports --descriptor_set_out=shop.bin shop.proto
```

Then serve it:

```rust
let reflection = ServerReflection::from_descriptor_set(include_bytes!("shop.bin"))?;
router.post("/grpc.reflection.v1.ServerReflection/ServerReflectionInfo", reflection.handler());
```

Register the `v1alpha` path as well if you want older clients to work.
Descriptors are handed back byte for byte, never decoded and re-encoded, and
a file comes back with its transitive imports.

With that in place:

```
$ grpcurl -cacert ca.pem localhost:8443 list
shop.Catalog

$ grpcurl -cacert ca.pem localhost:8443 describe shop.Catalog
shop.Catalog is a service:
service Catalog {
  rpc Bulk ( stream .shop.Item ) returns ( .shop.BulkReply );
  rpc Chat ( stream .shop.Msg ) returns ( stream .shop.Msg );
  rpc GetItem ( .shop.GetItemRequest ) returns ( .shop.Item );
  rpc Watch ( .shop.WatchRequest ) returns ( stream .shop.Item );
}
```

Extension methods (`file_containing_extension`,
`all_extension_numbers_of_type`) answer UNIMPLEMENTED. Serving them
properly needs a full descriptor pool rather than the index this keeps.

## Status codes

`grpc::status(code, message)` builds a response carrying a gRPC status, and
the `grpc::code` module names the standard ones. An `Err` out of a handler
is mapped for you, so the common path needs none of this.

## What is not here

- No code generation from `.proto` in the framework. Use `prost-build` in a
  `build.rs` and register the routes yourself; the method path is the only
  thing the router needs.
- No gRPC-Web. A browser needs a proxy.
