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

- spec types: `OpenApiSpec`, `Info`, `Server`, `PathItem`, `Operation`, `Parameter`, `RequestBody`, `Response`, `Schema`, `Components`
- builders/helpers: `OpenApiBuilder`, `get_operation`, `post_operation`
- traits: `ToSchema`, `AutoDocs`
- docs renderer: `generate_docs_html` (Swagger UI); `AutoDocs::with_auto_docs` serves `/openapi.json` and `/api/docs`

The document is written in code; nothing is read from the routes.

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
