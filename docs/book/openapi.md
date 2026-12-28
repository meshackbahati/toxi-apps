# OpenAPI & Swagger UI

`toxi-openapi` lets you describe your API as an OpenAPI 3.1 document in Rust
and serve it, with a Swagger UI page, from a Toxi router.

You write the document yourself with `OpenApiBuilder`. Nothing is read from
your routes or handlers, so the document says what you tell it to; keep it in
step with your handlers.

## Enabling it

```toml
[dependencies]
toxi = { version = "4", features = ["openapi"] } # also part of "full"
```

The crate is then at `toxi::openapi`, and `OpenApiBuilder`, `OpenApiSpec` and
`ToSchema` are in `toxi::prelude`. You can also depend on `toxi-openapi = "4"`
directly. The crate has no feature flags of its own.

## A whole program

```rust,no_run
use toxi::prelude::*;
use toxi::openapi::{
    get_operation, post_operation, AutoDocs, Parameter, PathItem, RequestBody,
    Response as Doc, Schema,
};

async fn list_users(_req: Request) -> Result<Response> {
    Ok(Response::json(["ada", "grace"]))
}

async fn create_user(_req: Request) -> Result<Response> {
    Ok(Response::json(json!({ "id": 1 })))
}

#[tokio::main]
async fn main() -> Result<()> {
    let spec = OpenApiBuilder::new("Users API", "1.0.0")
        .description("Everything about users")
        .server("http://localhost:3000", Some("local".to_string()))
        .path(
            "/users",
            PathItem::default()
                .with_get(
                    get_operation("List users")
                        .add_tag("users")
                        .add_parameter(Parameter::query("page", Schema::integer()))
                        .add_response("200", Doc::json("a page of users", Schema::array(Schema::string()))),
                )
                .with_post(
                    post_operation("Create a user")
                        .add_tag("users")
                        .with_request_body(RequestBody::json(Schema::string()))
                        .add_response("201", Doc::new("created"))
                        .add_response("400", Doc::new("bad input")),
                ),
        )
        .build();

    let mut router = Router::new();
    router.get("/users", list_users);
    router.post("/users", create_user);

    Server::new(router.with_auto_docs(spec))
        .listen("127.0.0.1:3000")
        .await
}
```

This serves the API on port 3000, the document at `/openapi.json` and
Swagger UI at `/api/docs`. The crate's own `Response` (a documented response)
shares its name with the HTTP response in the prelude, hence the rename to
`Doc` here.

## Building schemas

```rust
use std::collections::HashMap;
use toxi::openapi::Schema;

let user = Schema::object(HashMap::from([
    ("id".to_string(), Schema::integer()),
    ("name".to_string(), Schema::string()),
    ("tags".to_string(), Schema::array(Schema::string())),
]));

let json = serde_json::to_value(&user).unwrap();
assert_eq!(json["type"], "object");
assert_eq!(json["properties"]["tags"]["items"]["type"], "string");
```

The constructors are `string`, `integer`, `number`, `boolean`, `object` and
`array`. That is the whole of what `Schema` models: there is no `$ref`,
`oneOf`, `anyOf`, `enum`, `format`, `nullable` or `required` list. If you need
those, write the JSON by hand and serve it as a file.

`Schema` serializes and does not read back faithfully, so use it to write
documents and `serde_json::Value` to read them.

### Schemas from Rust types

`ToSchema` gives the schema for a type:

| Type | Schema |
|---|---|
| `String` | `{"type":"string"}` |
| `bool` | `{"type":"boolean"}` |
| `i32`, `i64`, `u32`, `u64` | `{"type":"integer"}` |
| `f32`, `f64` | `{"type":"number"}` |
| `Vec<T>` where `T: ToSchema` | `{"type":"array","items":...}` |

Nothing else is covered (not `&str`, `Option<T>`, maps or your structs) and
there is no derive. Implement it by hand where you want it:

```rust
use std::collections::HashMap;
use toxi::openapi::{Schema, ToSchema};

struct User {
    id: u64,
    name: String,
}

impl ToSchema for User {
    fn schema() -> Schema {
        Schema::object(HashMap::from([
            ("id".to_string(), u64::schema()),
            ("name".to_string(), String::schema()),
        ]))
    }
}

let list = serde_json::to_value(<Vec<User> as ToSchema>::schema()).unwrap();
assert_eq!(list["items"]["properties"]["id"]["type"], "integer");
# let _ = User { id: 1, name: String::new() };
```

## Describing operations

`get_operation(summary)` and `post_operation(summary)` start an operation;
they return the same thing, the two names only say which you meant. Chain the
rest:

```rust
use toxi::openapi::{get_operation, Parameter, Response, Schema};

let op = get_operation("Fetch a user")
    .with_description("By id. 404 when there is no such user.")
    .add_tag("users")
    .add_parameter(Parameter::path("id", Schema::integer()))
    .add_parameter(Parameter::query("expand", Schema::string()).required(false))
    .add_parameter(Parameter::header("x-request-id", Schema::string()).with_description("for tracing"))
    .add_response("200", Response::json("the user", Schema::string()))
    .add_response("404", Response::new("no such user"));

let json = serde_json::to_value(&op).unwrap();
assert_eq!(json["parameters"][0]["in"], "path");
assert_eq!(json["parameters"][0]["required"], true);
assert!(json["responses"]["404"].get("content").is_none());
```

`Parameter` has `query`, `path`, `header` and `cookie` constructors. A path
parameter is required; the others leave `required` unset, which readers take
as false, unless you call `.required(true)`.

### Request bodies

A described request body is written under OpenAPI's `requestBody` key, which
is where Swagger UI and client generators look for it:

```rust
use toxi::openapi::{post_operation, RequestBody, Response, Schema};

let op = post_operation("Create a user")
    .with_request_body(RequestBody::json(Schema::string()).with_description("the user"))
    .add_response("201", Response::new("created"));

let json = serde_json::to_value(&op).unwrap();
let body = &json["requestBody"];
assert_eq!(body["required"], true);
assert_eq!(body["content"]["application/json"]["schema"]["type"], "string");
```

`RequestBody::json` is required unless you call `.required(false)`.

### Paths

A `PathItem` holds up to four operations: `with_get`, `with_post`, `with_put`
and `with_delete`. There is no slot for `patch`, `head`, `options` or
`trace`.

```rust
use toxi::openapi::{get_operation, post_operation, OpenApiBuilder, PathItem, Response};

let spec = OpenApiBuilder::new("Users API", "1.0.0")
    .path(
        "/users/{id}",
        PathItem::default()
            .with_get(get_operation("Fetch").add_response("200", Response::new("ok")))
            .with_delete(post_operation("Delete").add_response("204", Response::new("gone"))),
    )
    .build();

assert!(spec.paths["/users/{id}"].put.is_none());
```

Note that OpenAPI writes path parameters as `{id}`, whatever syntax your
router uses for the route itself.

Things to know:

- Give every operation at least one response. OpenAPI requires one, and
  nothing here adds it for you.
- Adding the same status twice keeps the last one. Calling `.path` twice with
  the same path keeps the last `PathItem`.
- Paths are kept in a `HashMap`, so their order in the JSON can change
  between runs. Sort it if you commit the file.

## The document

`OpenApiBuilder::new(title, version)` starts a document with
`"openapi": "3.1.0"`. Empty optional fields are left out of the JSON.

```rust
use toxi::openapi::OpenApiBuilder;

let spec = OpenApiBuilder::new("Users API", "1.0.0").build();
let json = serde_json::to_value(&spec).unwrap();

assert_eq!(json["openapi"], "3.1.0");
assert_eq!(json["info"]["title"], "Users API");
assert!(json.get("servers").is_none());
```

`to_json` gives pretty-printed JSON. It borrows the builder, so call it
before `build()`:

```rust
use toxi::openapi::OpenApiBuilder;

let builder = OpenApiBuilder::new("Users API", "1.0.0").description("pretty printed");
let text = builder.to_json().unwrap();
assert!(text.contains("\"title\": \"Users API\""));

let spec = builder.build();
assert_eq!(spec.info.version, "1.0.0");
```

The builder has no method for `components`. Set the field on the built value:

```rust
use std::collections::HashMap;
use toxi::openapi::{Components, OpenApiBuilder, Schema};

let mut spec = OpenApiBuilder::new("Users API", "1.0.0").build();
spec.components = Some(Components {
    schemas: Some(HashMap::from([("UserId".to_string(), Schema::integer())])),
});

let json = serde_json::to_value(&spec).unwrap();
assert_eq!(json["components"]["schemas"]["UserId"]["type"], "integer");
```

Since `Schema` has no `$ref`, nothing in the document can point at a
component; they are listed for readers only.

## Serving it

`with_auto_docs` (from the `AutoDocs` trait) adds two routes to a router:

| Route | Serves |
|---|---|
| `GET /openapi.json` | the document, as `application/json` |
| `GET /api/docs` | Swagger UI, as `text/html` |

```rust
use toxi::core::{Body, Router};
use toxi::openapi::{AutoDocs, OpenApiBuilder};

# #[tokio::main]
# async fn main() {
let spec = OpenApiBuilder::new("Users API", "1.0.0").build();
let router = Router::new().with_auto_docs(spec);

let req = http::Request::get("/openapi.json").body(Body::empty()).unwrap();
let res = router.handle(req).await.unwrap();
assert_eq!(res.status(), 200);
# }
```

It takes the router by value and returns it. The two paths are fixed, and
both bodies are rendered once when you call it, so changing the document
means building the router again. With an `Application`, call
`app.into_router()` first.

To use other paths, or put the docs behind auth, serve them yourself:
`generate_docs_html(&spec)` returns the page and `serde_json::to_vec(&spec)`
the document.

```rust
use toxi::openapi::{generate_docs_html, OpenApiBuilder};

let spec = OpenApiBuilder::new("Users API", "1.0.0").build();
let html = generate_docs_html(&spec);

assert!(html.contains("<title>Users API - API Documentation</title>"));
```

A handler that serves the document from a route of your choosing:

```rust
use toxi::prelude::*;

async fn spec(_req: Request) -> Result<Response> {
    let spec = OpenApiBuilder::new("Users API", "1.0.0").build();
    Ok(Response::json(spec))
}

let mut router = Router::new();
router.get("/internal/openapi.json", spec);
```

## Gotchas

- The Swagger UI page loads `swagger-ui-dist@5` from `cdn.jsdelivr.net`, so
  the browser viewing it needs internet access.
- The page embeds the whole document, as `/openapi.json` serves it. Leave out
  anything you would not publish.
- The document is only as accurate as you keep it. A route you add without
  describing it does not appear, and a described one you remove stays.
