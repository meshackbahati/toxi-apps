# OpenAPI & API docs

`toxi-openapi` writes an OpenAPI 3.1 document from your routes and handler
types, and serves it with a docs page. You do not write the schema.

- Paths, methods and path parameters come from the router.
- Query parameters, request bodies and path parameter types come from the
  handler's arguments. Responses come from its return type.
- The doc comment on a handler becomes its summary and description.
- Your serde attributes are respected: `rename`, `rename_all`, `skip`,
  `flatten`, `default`, `skip_serializing_if`, and every enum tagging.

## Enabling it

```toml
[dependencies]
toxi = { version = "4", features = ["openapi"] } # also part of "full"
schemars = "1"
```

`schemars` gives you `#[derive(JsonSchema)]`. If you would rather not add
it, write `use toxi::openapi::schemars;` in each module that derives it, as
the examples on this page do.

The crate is at `toxi::openapi`, and `JsonSchema`, `OpenApiExt`,
`OpenApiBuilder`, `OpenApiSpec` and `ToSchema` are in `toxi::prelude`. You can
also depend on `toxi-openapi = "4"` directly. With the feature off, none of
this is compiled and the router records nothing.

## A whole program

```rust,no_run
use serde::{Deserialize, Serialize};
use toxi::openapi::{api, schemars, JsonSchema, OpenApiExt};
use toxi::prelude::*;

#[derive(Serialize, JsonSchema)]
struct User {
    id: u64,
    name: String,
}

#[derive(Deserialize, JsonSchema)]
struct NewUser {
    name: String,
}

#[derive(Deserialize, JsonSchema)]
struct Page {
    /// Which page, from 1.
    page: Option<u32>,
}

/// List users
#[api(tag = "users")]
async fn list_users(Query(_p): Query<Page>) -> Json<Vec<User>> {
    Json(vec![User { id: 1, name: "ada".into() }])
}

/// Create a user
///
/// Needs a token.
#[api(tag = "users", security = "bearer", response(201, "created", body = User))]
async fn create_user(Json(new): Json<NewUser>) -> Result<Json<User>> {
    Ok(Json(User { id: 2, name: new.name }))
}

/// Fetch a user
#[api(tag = "users", response(404, "no such user"))]
async fn show_user(Path(id): Path<u64>) -> Result<Json<User>> {
    Ok(Json(User { id, name: "ada".into() }))
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/users", list_users);
    router.post("/users", create_user);
    router.get("/users/:id", show_user);

    router
        .openapi("/openapi.json")
        .title("Users API")
        .version("1.0.0")
        .description("Everything about users")
        .bearer_auth()
        .docs_ui("/docs");

    Server::new(router).listen("127.0.0.1:3000").await
}
```

This serves the API on port 3000, the document at `/openapi.json` and the
docs page at `/docs`.

Call `openapi` after your other routes: the document is written from the
routes registered so far, when the statement ends. Routes added later are
not in it.

## What comes from where

| In the handler | In the document |
|---|---|
| route `/users/:id` | path `/users/{id}`, a required `id` parameter |
| route `/files/*rest` | path `/files/{rest}` |
| `Path<u64>` | `id` typed as an integer |
| `Path<(String, u32)>` | parameters typed by position |
| `Path<MyStruct>` | parameters typed by field name |
| `Query<Page>` | one query parameter per field, required unless `Option` or `default` |
| `Json<T>` | an `application/json` body |
| `Form<T>` | an `application/x-www-form-urlencoded` body |
| `RawBody<String>` | a `text/plain` body |
| `RawBody<Bytes>`, `RawBody<Vec<u8>>` | an `application/octet-stream` body |
| `Multipart` | a `multipart/form-data` body |
| `State<T>`, `Cookies`, `Request` | nothing |
| returns `Json<T>` | `200` with a JSON body |
| returns `Result<Json<T>>` | that, plus a `default` error response `{"error": "..."}` |
| returns `Response` | `200` with no body described |
| doc comment | first paragraph is the summary, the rest the description |
| function name | `operationId` |

Named types become `$ref`s into `components/schemas`. Request types follow
serde's deserialize rules and response types its serialize rules, so a field
with `#[serde(default)]` is optional in a request and one with
`skip_serializing_if` is optional in a response.

## `#[api]`

`#[api]` is optional. A route without it is still in the document, with what
the router knows on its own: its path parameters as strings, that it reads a
JSON or form body, that it returns JSON. With it, the handler's doc comment
and real argument types are used, plus these options:

| Option | Does |
|---|---|
| `tag = "users"`, `tags("a", "b")` | group it |
| `operation_id = "getUser"` | replace the function name |
| `summary = "..."`, `description = "..."` | replace the doc comment |
| `response(404)` | add a response, described by its reason phrase |
| `response(404, "no such user")` | with your words |
| `response(409, "taken", body = Conflict)` | with a JSON body |
| `security = "bearer"`, `security("bearer", "api_key")` | require schemes |
| `public` | no security, whatever the document requires |
| `deprecated` | mark it |
| `hidden` | leave it out |
| `strict` | fail to compile if an argument or return type has no schema |

A type without `JsonSchema` does not stop the build: its body is documented
as any JSON. `strict` makes that an error.

`#[api]` goes on free functions, not methods or generic functions. A handler
wrapped in a closure is a different type, so its route gets the router's view
only.

## Security

The scheme names match what `toxi-auth` checks:

```rust
use toxi::openapi::{OpenApiExt, SecurityScheme};
use toxi::prelude::*;

let mut router = Router::new();
router
    .openapi("/openapi.json")
    .bearer_auth()                // "bearer": Authorization: Bearer <jwt>
    .api_key_auth()               // "api_key": X-API-Key
    .security_scheme("session", SecurityScheme::api_key_cookie("sid"))
    .security("bearer");          // every operation, unless marked public
```

Then `#[api(security = "api_key")]` on a handler, or `#[api(public)]` to opt
one out of the document-wide `security`.

## The docs page

`docs_ui(path)` serves RapiDoc, from your binary by default, so the page works
offline. Swagger UI and Scalar load from `cdn.jsdelivr.net` at a pinned
version:

```rust
use toxi::openapi::{OpenApiExt, Ui};
use toxi::prelude::*;

let mut router = Router::new();
router.openapi("/openapi.json").ui(Ui::SwaggerUi).docs_ui("/docs");
```

The page and the document are public. To put them behind auth, get the
document yourself and serve it from your own handler.

## More settings

Everything else goes on the same chain: `description`, `server`, `tag` (a tag
with a description), `nest` and `map`.

```rust
use toxi::openapi::OpenApiExt;
use toxi::prelude::*;

let admin = Router::new();
let mut router = Router::new();
router
    .openapi("/openapi.json")
    .description("Everything about users.")
    .server("https://api.example.com")
    .tag("users", "People with accounts")
    // routes of a router you serve under /admin some other way
    .nest("/admin", &admin)
    // anything else, on the finished document
    .map(|spec| spec.info.title.push_str(" (beta)"));
```

## The document without serving it

For a test, or to commit the file so a review shows every API change, use
`OpenApi` directly:

```rust
use toxi::openapi::OpenApi;
use toxi::prelude::*;

async fn show(Path(id): Path<u64>) -> Json<u64> {
    Json(id)
}

let mut router = Router::new();
router.get("/items/:id", show);

let spec = OpenApi::new("Items", "1.0.0").document(&router);
let op = spec.paths["/items/{id}"].get.as_ref().unwrap();
assert_eq!(op.parameters.as_ref().unwrap()[0].name, "id");

let json: String = spec.to_json();
assert!(json.contains("\"openapi\": \"3.1.0\""));
```

Maps in the document are sorted, so the output is the same on every run and a
committed copy diffs cleanly.

## Schemas

`Schema::of::<T>()` gives the schema of any `JsonSchema` type, and `ToSchema`
is implemented for every one of them:

```rust
use serde::Serialize;
use toxi::openapi::{schemars, JsonSchema, Schema, ToSchema};

#[derive(Serialize, JsonSchema)]
struct User {
    id: u64,
    name: String,
}

let list = serde_json::to_value(<Vec<User> as ToSchema>::schema()).unwrap();
assert_eq!(list["type"], "array");
assert_eq!(serde_json::to_value(Schema::of::<String>()).unwrap()["type"], "string");
# let _ = User { id: 1, name: String::new() };
```

The constructors `string`, `integer`, `number`, `boolean`, `object`, `array`
and `reference` build schemas by hand. `Schema` reads back exactly what it
wrote, including keywords it has no variant for, which are kept as JSON in
`Schema::Json`:

```rust
use toxi::openapi::Schema;

let user = Schema::object([
    ("id", Schema::integer()),
    ("tags", Schema::array(Schema::string())),
]);

let json = serde_json::to_value(&user).unwrap();
assert_eq!(json["properties"]["tags"]["items"]["type"], "string");

let back: Schema = serde_json::from_value(json).unwrap();
assert_eq!(back, user);
```

## Writing a document by hand

`OpenApiBuilder` and the types in `toxi::openapi` describe a document
yourself, for an API that is not a Toxi router or for parts the handlers
cannot say:

```rust
use std::collections::BTreeMap;
use toxi::openapi::{
    get_operation, Components, OpenApiBuilder, Parameter, PathItem, Response as Doc, Schema,
};

let mut spec = OpenApiBuilder::new("Users API", "1.0.0")
    .path(
        "/users/{id}",
        PathItem::default().with_get(
            get_operation("Fetch a user")
                .add_tag("users")
                .add_parameter(Parameter::path("id", Schema::integer()))
                .add_response("200", Doc::json("the user", Schema::reference("User")))
                .add_response("404", Doc::new("no such user")),
        ),
    )
    .build();

spec.components = Some(Components {
    schemas: Some(BTreeMap::from([(
        "User".to_string(),
        Schema::object([("id", Schema::integer()), ("name", Schema::string())]),
    )])),
    security_schemes: None,
});

let json = serde_json::to_value(&spec).unwrap();
assert_eq!(json["paths"]["/users/{id}"]["get"]["parameters"][0]["in"], "path");
assert_eq!(json["components"]["schemas"]["User"]["type"], "object");
```

The crate's own `Response` (a documented response) shares its name with the
HTTP response in the prelude, hence the rename to `Doc` here. `PathItem` has
`with_get`, `with_post`, `with_put`, `with_delete` and `with_patch`. OpenAPI
writes path parameters as `{id}`, whatever syntax your router uses for the
route itself.

`with_auto_docs(spec)` (from the `AutoDocs` trait) serves a hand-written
document at `/openapi.json` with Swagger UI at `/api/docs`:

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

## Gotchas

- `Query<T>` needs a struct to list parameters. A map is skipped.
- A catch-all `*rest` becomes one `{rest}` parameter; OpenAPI has no
  parameter that spans slashes.
- The document embeds whatever the handlers describe. Mark internal routes
  `#[api(hidden)]` if you would not publish them.
