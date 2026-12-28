# OpenAPI & Swagger UI

`toxi-openapi` lets you write an OpenAPI 3.1 document in Rust and serve it,
with Swagger UI, from a Toxi router. The document is written by hand with
`OpenApiBuilder`; nothing is read from your routes.

```rust
use toxi::core::Router;
use toxi::openapi::{
    get_operation, AutoDocs, OpenApiBuilder, Parameter, PathItem, Response, Schema,
};

let spec = OpenApiBuilder::new("Users API", "1.0.0")
    .description("Everything about users")
    .path(
        "/users",
        PathItem::default().with_get(
            get_operation("List users")
                .add_tag("Users")
                .add_parameter(Parameter::query("page", Schema::integer()))
                .add_response("200", Response::json("a page", Schema::array(Schema::string()))),
        ),
    )
    .build();

// GET /openapi.json and GET /api/docs (Swagger UI)
let router = Router::new().with_auto_docs(spec);
# let _ = router;
```

`with_auto_docs` mounts the two paths shown; to serve the UI elsewhere, call
`generate_docs_html(&spec)` and return the HTML from your own route.

## Enabling OpenAPI

To enable OpenAPI support, add the `openapi` feature to your `Cargo.toml`:

```toml
[dependencies]
toxi = { version = "4", features = ["openapi"] } # also part of "full"
```

## Configuration

In your `toxi.toml`, you can configure the OpenAPI metadata:

```toml
[api]
title = "My Professional API"
version = "1.0.0"
description = "A high-performance Rust API built with Toxi."
contact_email = "dev@example.com"
license = "MIT OR Apache-2.0"

[api.swagger]
enabled = true
path = "/docs"
theme = "classic" # options: classic, dark, modern
```

## Automated Schema Generation

Toxi automatically inspects your `router` and `handlers` to derive the API schema. For types to appear in the schema, they should implement `JsonSchema` (from the `schemars` crate, which is re-exported).

### Example Model

```rust,ignore
// No schema is derived from this; toxi-openapi has no JsonSchema support.
use toxi::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Model, sqlx::FromRow)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    pub email: String,
    pub name: String,
}
```

### Handler with Metadata

You can use the `#[api_operation]` macro to add specific metadata to your handlers:

```rust,ignore
// toxi-openapi has no #[api_operation] macro; use get_operation() instead.
use toxi::prelude::*;

#[api_operation(
    summary = "List all users",
    description = "Returns a paginated list of active users from the database.",
    tags = ["Users"]
)]
async fn list_users(db: State<DbPool>) -> Result<Response> {
    let users = User::find_all(&db).await?;
    Ok(Response::json(users))
}
```

## Accessing the UI

Once your server is running, navigate to the path defined in your configuration (default is `/docs`). You will find a fully interactive Swagger UI where you can:

- **Explore Endpoints**: See all available routes, methods, and parameters.
- **Inspect Schemas**: View the JSON structure of requests and responses.
- **Try it out**: Execute real requests against your running server directly from the browser.

## Security Schemes

Toxi's OpenAPI integration supports various security schemes:

### JWT Bearer Authentication

```rust,ignore
// Router has no api_security method and toxi-openapi no SecurityScheme type.
router.api_security("jwt", SecurityScheme::Http {
    scheme: "bearer".to_string(),
    bearer_format: Some("JWT".to_string()),
});
```

### API Key Authentication

```rust,ignore
// Router has no api_security method and toxi-openapi no SecurityScheme type.
router.api_security("api_key", SecurityScheme::ApiKey {
    name: "X-API-KEY".to_string(),
    in_: "header".to_string(),
});
```

## Best Practices

1. **Keep Summary Short**: Use the `summary` field for a concise overview.
2. **Use Tags**: Group related endpoints using `tags` for better navigation in the UI.
3. **Document Errors**: Use the `responses` attribute in `#[api_operation]` to document common error states (400, 401, 404).
4. **Version Your API**: Use the versioning features of Toxi to keep your OpenAPI docs in sync with your API lifecycle.
