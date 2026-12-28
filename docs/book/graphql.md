# GraphQL Integration

`toxi-graphql` serves a [Juniper](https://docs.rs/juniper) schema from a Toxi
router. You write the schema with Juniper's macros, hand it to a
`GraphQLHandler` along with a way to build your context, and mount it. The
handler answers `POST /graphql` (single requests and batches) and, if you ask
for it, serves Juniper's playground page on `GET` at the same path.

The handler is generic over your own query, mutation and subscription roots,
and the context type comes from your query root. The only trait you implement
is Juniper's `juniper::Context`.

## Enabling it

Juniper 0.15 is what the schema is written in, so it is a direct dependency
of your app:

```toml
[dependencies]
toxi = "4"
toxi-graphql = "4"
juniper = "0.15"
```

The `graphql` feature on `toxi` (also part of `full`) puts `GraphQLHandler`
and `GraphQLSchema` in `toxi::prelude`. The rest of the crate
(`ResolverExtension`, `ResolverRegistry`, `Context`) is reached as
`toxi_graphql::...`, which needs the `toxi-graphql` line above.

`toxi-graphql` has one feature of its own, `database`, on by default. It adds
`Context::with_database` to the ready-made context described at the end.
Use `default-features = false` to leave `toxi-db` out.

## A whole program

A blog with a query, a mutation and some shared state:

```rust,no_run
use std::sync::{Arc, Mutex};

use juniper::{EmptySubscription, FieldResult, GraphQLObject, RootNode};
use toxi::prelude::*;
use toxi_graphql::GraphQLHandler;

#[derive(Clone, GraphQLObject)]
struct Post {
    id: i32,
    title: String,
}

// Built fresh for every request. The Arc is what survives between them.
struct Blog {
    posts: Arc<Mutex<Vec<Post>>>,
}
impl juniper::Context for Blog {}

struct Query;

#[juniper::graphql_object(Context = Blog)]
impl Query {
    fn posts(ctx: &Blog) -> Vec<Post> {
        ctx.posts.lock().unwrap().clone()
    }

    fn post(ctx: &Blog, id: i32) -> Option<Post> {
        ctx.posts.lock().unwrap().iter().find(|p| p.id == id).cloned()
    }
}

struct Mutation;

#[juniper::graphql_object(Context = Blog)]
impl Mutation {
    fn publish(ctx: &Blog, title: String) -> FieldResult<Post> {
        if title.trim().is_empty() {
            return Err("title is empty".into());
        }
        let mut posts = ctx.posts.lock().unwrap();
        let post = Post { id: posts.len() as i32 + 1, title };
        posts.push(post.clone());
        Ok(post)
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let store = Arc::new(Mutex::new(Vec::new()));

    let schema = RootNode::new(Query, Mutation, EmptySubscription::<Blog>::new());
    let handler = GraphQLHandler::with_context(schema, move || Blog {
        posts: store.clone(),
    })
    .with_playground(cfg!(debug_assertions));

    let mut router = Router::new();
    router.get("/health", || async { Ok::<_, Error>(Response::text("ok")) });
    handler.mount(&mut router)?;

    Server::new(router).listen("127.0.0.1:3000").await
}
```

Then:

```bash
curl -s localhost:3000/graphql \
  -H 'content-type: application/json' \
  -d '{"query":"mutation { publish(title: \"hello\") { id title } }"}'
```

Juniper turns snake_case Rust names into camelCase GraphQL names, so a
resolver `fn post_count` is queried as `postCount`.

## Building the context

A new context is built for every request, by one of:

| Constructor | Use it when |
|---|---|
| `GraphQLHandler::new(schema)` | your context implements `Default` |
| `GraphQLHandler::with_context(schema, factory)` | it needs something passed in, like a pool or a shared store |
| `handler.with_context_factory(factory)` | you want to swap the factory on an existing handler |

```rust
# use juniper::{EmptyMutation, EmptySubscription, RootNode};
# use toxi_graphql::GraphQLHandler;
#[derive(Clone)]
struct Pool(String);

struct Ctx {
    pool: Pool,
}
impl juniper::Context for Ctx {}

struct Query;

#[juniper::graphql_object(Context = Ctx)]
impl Query {
    fn dsn(ctx: &Ctx) -> String {
        ctx.pool.0.clone()
    }
}

let pool = Pool("postgres://localhost/app".to_string());

let schema = RootNode::new(
    Query,
    EmptyMutation::<Ctx>::new(),
    EmptySubscription::<Ctx>::new(),
);

// called once per request, so clone what it captures
let handler = GraphQLHandler::with_context(schema, move || Ctx {
    pool: pool.clone(),
});
# let _ = handler;
```

The factory takes no arguments, so it cannot see the HTTP request. If a
resolver needs headers or the signed-in user, deal with them in middleware in
front of the endpoint.

Resolvers get the context by shared reference. Anything a mutation changes
has to sit behind a lock or another handle that allows it, as the `Mutex` in
the program above does.

## Mounting

```rust
# use juniper::{EmptyMutation, EmptySubscription, RootNode};
# use toxi::core::Router;
# use toxi_graphql::GraphQLHandler;
# #[derive(Default)]
# struct Ctx;
# impl juniper::Context for Ctx {}
# struct Query;
# #[juniper::graphql_object(Context = Ctx)]
# impl Query { fn ok() -> bool { true } }
# let schema = RootNode::new(Query, EmptyMutation::<Ctx>::new(), EmptySubscription::<Ctx>::new());
let handler = GraphQLHandler::new(schema);
let mut router = Router::new();

handler.mount(&mut router).unwrap();                    // /graphql
handler.mount_at(&mut router, "/api/graphql").unwrap(); // your own path
```

`mount` and `mount_at` borrow the handler, so one handler can be mounted more
than once. With an `Application`, mount on `app.router_mut()`.

To check the wiring before you have a schema of your own, `create_handler()`
returns a handler for a small built-in schema with `apiVersion` and
`healthCheck` queries and an `addTodo` mutation:

```rust
# use toxi::core::Router;
let mut router = Router::new();
toxi_graphql::create_handler().mount(&mut router).unwrap();
```

## The playground

```rust
# use toxi::core::Router;
# let mut router = Router::new();
let handler = toxi_graphql::create_handler().with_playground(cfg!(debug_assertions));
handler.mount(&mut router).unwrap();
```

`with_playground(true)` adds `GET` on the endpoint's path, serving Juniper's
playground page. It is off unless you turn it on, because it lets anyone
browse the whole schema; with it off there is no `GET` route at all. The line
above turns it on in debug builds only.

## Batching

Send a JSON array of requests and you get an array of results back, in the
same order:

```json
[{"query":"{ apiVersion }"}, {"query":"{ healthCheck }"}]
```

```json
[{"data":{"apiVersion":"1.0"}}, {"data":{"healthCheck":true}}]
```

## Testing a schema

The router can be called in process, so a test needs no port:

```rust
use toxi::core::{Body, BodyExt, Router};

# #[tokio::main]
# async fn main() {
let mut router = Router::new();
toxi_graphql::create_handler().mount(&mut router).unwrap();

let req = http::Request::builder()
    .method("POST")
    .uri("/graphql")
    .header("content-type", "application/json")
    .body(Body::from(r#"{"query":"{ apiVersion healthCheck }"}"#))
    .unwrap();

let res = router.handle(req).await.unwrap();
assert_eq!(res.status(), 200);

let bytes = res.into_inner().into_body().collect().await.unwrap().to_bytes();
let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
assert_eq!(json["data"]["apiVersion"], "1.0");
assert_eq!(json["data"]["healthCheck"], true);
# }
```

## Errors

| What happened | Result |
|---|---|
| the body is not JSON shaped like a GraphQL request | `Error::BadRequest`, a 400 |
| execution could not complete inside the server | `Error::InternalServerError`, a 500 |
| a resolver returned an error, or the query does not validate | 200, with an `errors` array in the body |

A failing field is reported the GraphQL way, inside a 200 response:

```rust
use toxi::core::{Body, BodyExt, Error, Router};

# #[tokio::main]
# async fn main() {
let mut router = Router::new();
toxi_graphql::create_handler().mount(&mut router).unwrap();

let post = |body: &'static str| {
    http::Request::builder()
        .method("POST")
        .uri("/graphql")
        .body(Body::from(body))
        .unwrap()
};

// not a GraphQL request
let err = router.handle(post("hello")).await.err().unwrap();
assert!(matches!(err, Error::BadRequest(_)));

// a field that does not exist
let res = router.handle(post(r#"{"query":"{ nope }"}"#)).await.unwrap();
assert_eq!(res.status(), 200);
let bytes = res.into_inner().into_body().collect().await.unwrap().to_bytes();
let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
assert!(json["errors"].is_array());
# }
```

## Resolver extensions

An extension runs code before and after each request is executed, for
logging or metrics. Both the trait and the registry are generic over your
context type.

```rust
use toxi_graphql::{GraphQLHandler, ResolverExtension, ResolverRegistry};
# use juniper::{EmptyMutation, EmptySubscription, RootNode};

#[derive(Default)]
struct Blog;
impl juniper::Context for Blog {}

struct Trace;

impl ResolverExtension<Blog> for Trace {
    fn before_execute(&self, request: &str, _ctx: &Blog) {
        tracing::debug!(request, "graphql in");
    }

    fn after_execute(&self, _request: &str, _ctx: &Blog) {
        tracing::debug!("graphql done");
    }
}

# struct Query;
# #[juniper::graphql_object(Context = Blog)]
# impl Query { fn ok() -> bool { true } }
# let schema = RootNode::new(Query, EmptyMutation::<Blog>::new(), EmptySubscription::<Blog>::new());
let mut registry = ResolverRegistry::new();
registry.register(Trace);
assert_eq!(registry.len(), 1);

let handler = GraphQLHandler::new(schema).with_extensions(registry);
# let _ = handler;
```

Both methods have empty defaults, so implement only the one you need.
`request` is the raw request body as text, the whole array for a batch, and
the hooks run once per HTTP request. Extensions only observe; to reject a
request, use middleware.

## A ready-made context

If you would rather not write a context type, `toxi_graphql::Context` holds
typed values by key and, with the `database` feature, an optional
`Box<dyn toxi_db::Database>` in its `database` field. It implements
`Default`, so `GraphQLHandler::new` works with it.

```rust
use toxi_graphql::Context;

let mut ctx = Context::new();
ctx.insert_extension("request_id".to_string(), "abc-123".to_string());

assert_eq!(
    ctx.get_extension::<String>("request_id").map(String::as_str),
    Some("abc-123")
);

ctx.remove_extension("request_id");
assert!(!ctx.contains_extension("request_id"));
```

`get_extension` returns `None` when the key is missing or holds another type.

## Limits

- Subscriptions are not served. A schema may declare a subscription root, and
  its queries and mutations still work, but nothing answers a subscription.
- The context factory cannot see the request (see above).
- Queries run through Juniper's synchronous executor on a blocking thread, so
  resolvers are plain functions, not `async fn`.
- The playground page is the only `GET` the handler ever serves. Queries over
  `GET` with a query string are not accepted.
