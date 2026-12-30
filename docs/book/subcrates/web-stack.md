# Web/API Feature Crates

## `toxi-realtime`

Main modules/exports:

- SSE: `SseEvent`, `SseStream`, `SseConfig`
- pub/sub: `PubSub`, `Subscriber`, `Channel`
- event model: `Event`, `EventType`
- websocket: `WebSocketConnection`, `WebSocketManager`, `Message`, `Subscription`, `Received`, `WebSocketError`

The upgrade itself is toxi-core's `WebSocketUpgrade` (frames with the `ws` feature).

## `toxi-template`

Main APIs:

- `TemplateEngine`, `TemplateContext`, `Context`, `Template`, `TemplateError`
- parser/renderer modules
- filters module
- static files: `StaticFiles`, `serve_static`, `static_handler`

## `toxi-openapi`

Main APIs:

- from the routes: `OpenApiExt` (`router.openapi("/openapi.json")...docs_ui("/docs")`), `OpenApi::document`, the `#[api]` attribute, `JsonSchema` derive (from `schemars`)
- describing your own types: `OperationInput`, `OperationOutput`, `DescribeCx`, `ToSchema`
- security: `SecurityScheme`, `bearer_auth`, `api_key_auth`
- docs page: `Ui` (RapiDoc by default, Swagger UI, Scalar)
- by hand: `OpenApiBuilder`, `get_operation`, `post_operation`, the spec types (`OpenApiSpec`, `PathItem`, `Operation`, `Parameter`, `Schema`, `Components`), `AutoDocs::with_auto_docs`

The document is written from your routes and handler types; see [OpenAPI](../openapi.md).

## `toxi-graphql`

Main APIs:

- `GraphQLSchema`
- `Context`
- `ResolverExtension`, `ResolverRegistry`
- `GraphQLHandler`
- `create_handler()`

## `toxi-mail`

Main APIs:

- `Mailer`
- `Message`
- `SmtpTransport`, `SmtpConfig`
- `Attachment`

## `toxi-plugin`

Main APIs:

- plugin model: `Plugin`, `PluginInfo`, `PluginHook`, `HookResult`
- runtime: `PluginLoader`, `PluginManager`
- setup: `PluginConfig`, `create_manager`
