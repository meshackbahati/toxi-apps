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

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
use toxi_core::grpc;
# use toxi_core::{grpc, Router};
# #[derive(Clone, PartialEq, prost::Message)] struct GetItemRequest { #[prost(string, tag = "1")] sku: String }
# #[derive(Clone, PartialEq, prost::Message)] struct Item { #[prost(string, tag = "1")] sku: String, #[prost(int32, tag = "2")] n: i32 }
# fn demo(router: &mut Router) {

router.post(
    "/shop.Catalog/GetItem",
    grpc::unary(|req: GetItemRequest| async move {
        Ok(Item { sku: req.sku, n: 7 })
    }),
);
# }
```

`grpc::unary` handles the framing, the status trailers and the content type.
A browser that GETs the path gets 415 rather than a confusing parse error.

When the handler has to call something itself, take the context:

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
# use std::sync::Arc;
# use toxi_core::grpc::{self, GrpcClient, GrpcContext};
# use toxi_core::Router;
# #[derive(Clone, PartialEq, prost::Message)] struct OrderRequest { #[prost(string, tag = "1")] sku: String }
# #[derive(Clone, PartialEq, prost::Message)] struct Item { #[prost(string, tag = "1")] sku: String, #[prost(int32, tag = "2")] n: i32 }
# #[derive(Clone, PartialEq, prost::Message)] struct Order { #[prost(message, optional, tag = "1")] item: Option<Item> }
# fn demo(router: &mut Router, catalog: Arc<GrpcClient>) {
router.post(
    "/shop.Orders/GetOrder",
    grpc::unary_ctx(move |ctx: GrpcContext, req: OrderRequest| {
        let catalog = catalog.clone();
        async move {
            let item: Item = catalog
                .unary_with("/shop.Catalog/GetItem", &req, &ctx.outgoing())
                .await?;
            Ok(Order { item: Some(item) })
        }
    }),
);
# }
```

`ctx.outgoing()` is the metadata for the next hop, deadline included. That
is the whole point of passing it: see [Deadlines](#deadlines).

## Streaming

Three more constructors, one per shape. All of them hand you a
`GrpcContext` first.

**Server streaming**, one request and many replies. Return a `Stream`:

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
# use toxi_core::grpc::{self, GrpcContext, GrpcStream};
# use toxi_core::Router;
# use futures::StreamExt;
# #[derive(Clone, PartialEq, prost::Message)] struct WatchRequest { #[prost(string, tag = "1")] sku: String }
# #[derive(Clone, PartialEq, prost::Message)] struct Item { #[prost(string, tag = "1")] sku: String, #[prost(int32, tag = "2")] n: i32 }
# #[derive(Clone, PartialEq, prost::Message)] struct BulkReply { #[prost(int32, tag = "1")] total: i32 }
# #[derive(Clone, PartialEq, prost::Message)] struct Msg { #[prost(string, tag = "1")] text: String }
# fn demo(router: &mut Router) {
router.post(
    "/shop.Catalog/Watch",
    grpc::server_stream(|_ctx: GrpcContext, req: WatchRequest| {
        futures::stream::iter(
            (0..5).map(move |n| Ok(Item { sku: req.sku.clone(), n })),
        )
    }),
);
# }
```

**Client streaming**, many requests and one reply. You get a
`GrpcStream<Req>` to pull from:

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
# use toxi_core::grpc::{self, GrpcContext, GrpcStream};
# use toxi_core::Router;
# use futures::StreamExt;
# #[derive(Clone, PartialEq, prost::Message)] struct WatchRequest { #[prost(string, tag = "1")] sku: String }
# #[derive(Clone, PartialEq, prost::Message)] struct Item { #[prost(string, tag = "1")] sku: String, #[prost(int32, tag = "2")] n: i32 }
# #[derive(Clone, PartialEq, prost::Message)] struct BulkReply { #[prost(int32, tag = "1")] total: i32 }
# #[derive(Clone, PartialEq, prost::Message)] struct Msg { #[prost(string, tag = "1")] text: String }
# fn demo(router: &mut Router) {
router.post(
    "/shop.Catalog/Bulk",
    grpc::client_stream(|_ctx: GrpcContext, mut items: GrpcStream<Item>| async move {
        let mut total = 0;
        while let Some(item) = items.next().await {
            total += item?.n;
        }
        Ok(BulkReply { total })
    }),
);
# }
```

`collect_all()` is there when you genuinely want the lot in memory.

**Bidirectional**, a stream in and a stream out:

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
# use toxi_core::grpc::{self, GrpcContext, GrpcStream};
# use toxi_core::Router;
# use futures::StreamExt;
# #[derive(Clone, PartialEq, prost::Message)] struct WatchRequest { #[prost(string, tag = "1")] sku: String }
# #[derive(Clone, PartialEq, prost::Message)] struct Item { #[prost(string, tag = "1")] sku: String, #[prost(int32, tag = "2")] n: i32 }
# #[derive(Clone, PartialEq, prost::Message)] struct BulkReply { #[prost(int32, tag = "1")] total: i32 }
# #[derive(Clone, PartialEq, prost::Message)] struct Msg { #[prost(string, tag = "1")] text: String }
# fn demo(router: &mut Router) {
router.post(
    "/shop.Catalog/Chat",
    grpc::bidi_stream(|_ctx: GrpcContext, requests: GrpcStream<Msg>| {
        requests.map(|m| m.map(|m| Msg { text: m.text.to_uppercase() }))
    }),
);
# }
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

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
use toxi_core::grpc::GrpcClient;
# #[derive(Clone, PartialEq, prost::Message)] struct GetItemRequest { #[prost(string, tag = "1")] sku: String }
# #[derive(Clone, PartialEq, prost::Message)] struct Item { #[prost(string, tag = "1")] sku: String, #[prost(int32, tag = "2")] n: i32 }
# async fn demo(request: GetItemRequest) -> toxi_core::Result<()> {

let client = GrpcClient::new("https://catalog.internal:443")?;
let item: Item = client.unary("/shop.Catalog/GetItem", &request).await?;
# Ok(()) }
```

`https://` trusts the public roots and fills in port 443. `http://` is h2c.
Only `h2` is offered in ALPN, so a peer that will not agree is refused at
the handshake rather than answering a POST whose trailers never arrive.

For a private CA or client certificates:

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
use toxi_core::grpc::GrpcClient;
use toxi_core::tls::ClientTls;
# fn demo() -> toxi_core::Result<()> {

let tls = ClientTls::new()
    .private_roots_only()
    .root_ca_pem("mesh-ca.pem")?;
let client = GrpcClient::new("https://catalog.internal")?
    .with_tls(tls)?
    .server_name("catalog.internal")?;
# Ok(()) }
```

`client_auth_pem(cert, key)` on the same builder adds a client certificate
for mTLS.

The streaming halves mirror the server:

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
# use toxi_core::grpc::GrpcClient;
# #[derive(Clone, PartialEq, prost::Message)] struct WatchRequest { #[prost(string, tag = "1")] sku: String }
# #[derive(Clone, PartialEq, prost::Message)] struct Item { #[prost(string, tag = "1")] sku: String, #[prost(int32, tag = "2")] n: i32 }
# #[derive(Clone, PartialEq, prost::Message)] struct Msg { #[prost(string, tag = "1")] text: String }
# async fn demo(client: GrpcClient, req: WatchRequest) -> toxi_core::Result<()> {
let mut stream = client.server_stream::<_, Item>("/shop.Catalog/Watch", &req).await?;
while let Some(item) = stream.next().await {
    println!("{:?}", item?);
}

let (sink, mut replies) = client.bidi::<Msg, Msg>("/shop.Catalog/Chat").await?;
sink.send(&Msg { text: "hello".into() }).await?;
sink.finish();
# let _ = replies.next().await;
# Ok(()) }
```

`timeout` sets the deadline for unary calls, ten seconds unless you change
it. `stream_timeout` bounds a whole streaming call and is unset by default,
because a stream often lives as long as the thing it watches; the unary
timeout still bounds getting the stream started.

## Deadlines

A caller's `grpc-timeout` is parsed into a real deadline, and a handler can
read what is left of it:

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
# fn demo(ctx: toxi_core::grpc::GrpcContext) {
if ctx.expired() { /* ... */ }
let left: Option<std::time::Duration> = ctx.remaining();
# }
```

`remaining()` is `None` when the caller sent no deadline.

The part worth knowing: **the deadline survives a hop through plain HTTP**.
An edge service with a 1500 ms budget that calls a gRPC service, which calls
another, propagates the remaining time all the way down. Without that, an
inner call keeps working on an answer nobody is waiting for.

Pass `ctx.outgoing()` into the next call and it is carried for you. That
same metadata carries the W3C `traceparent`, so a trace id survives the
chain too.

## Health

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
use toxi_core::grpc::health::HealthRegistry;
# fn demo(router: &mut toxi_core::Router) {

let health = HealthRegistry::new();
health.set_serving("shop.Catalog");

router.post("/grpc.health.v1.Health/Check", health.handler());
# }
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

```rust,ignore
// Needs the `grpc` feature and `prost`, which the docs build leaves off.
use toxi_core::grpc::{reflection, ServerReflection};
# fn demo(router: &mut toxi_core::Router) -> toxi_core::Result<()> {

let reflection = ServerReflection::from_descriptor_set(include_bytes!("shop.bin"))?;
router.post(reflection::INFO, reflection.handler());
router.post(reflection::INFO_V1ALPHA, reflection.handler());
# Ok(()) }
```

`reflection::INFO` is `/grpc.reflection.v1.ServerReflection/ServerReflectionInfo`;
the `v1alpha` path is for older clients.
Descriptors are handed back byte for byte, never decoded and re-encoded, and
a file comes back with its transitive imports.

With that in place:

```text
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
