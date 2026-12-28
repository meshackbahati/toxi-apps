# Responses

In Toxi, responses are how you send data back to clients. The framework provides multiple ways to create responses, from simple text to complex HTML templates.

## Basic Response Types

Toxi provides several convenience methods on the `Response` type to create different kinds of responses:

### JSON Responses

The most common response type for APIs is JSON:

```rust
use toxi::prelude::*;
use serde_json::json;

async fn api_handler(_req: Request) -> Result<Response> {
    let data = json!({
        "message": "Hello, World!",
        "status": "success"
    });
    
    Ok(Response::json(data))
}
# let _ = api_handler;
```

### HTML Responses

For server-rendered content, you can create HTML responses:

```rust
# use toxi::prelude::*;
async fn home_page(_req: Request) -> Result<Response> {
    Ok(Response::html("<h1>Welcome to Toxi!</h1>"))
}
# let _ = home_page;
```

### Text Responses

For plain text responses:

```rust
# use toxi::prelude::*;
async fn plain_text_handler(_req: Request) -> Result<Response> {
    Ok(Response::text("This is plain text"))
}
# let _ = plain_text_handler;
```

### Empty Responses

Sometimes you just need to return an empty response with a specific status:

```rust
# use toxi::prelude::*;
async fn empty_ok(_req: Request) -> Result<Response> {
    Ok(Response::ok()) // 200 OK
}

async fn no_content(_req: Request) -> Result<Response> {
    Ok(Response::no_content()) // 204 No Content
}
# let _ = (empty_ok, no_content);
```

`with_status` changes the status of any of these and keeps the body:

```rust
# use toxi::prelude::*;
let accepted = Response::json(serde_json::json!({ "queued": true }))
    .with_status(StatusCode::ACCEPTED);
assert_eq!(accepted.status(), StatusCode::ACCEPTED);
```

## Using the Response Utilities

The `json_response!` macro is shorthand for `Response::json(json!(...))`:

```rust
use toxi::prelude::*;
use toxi::json_response;

async fn alternative_json(_req: Request) -> Result<Response> {
    Ok(json_response!({ "data": "value" }))
}
# let _ = alternative_json;
```

## Custom Responses

For more control, you can create custom responses with specific headers and status codes:

```rust
# use toxi::prelude::*;
use http::header::{CONTENT_TYPE, LOCATION};

async fn custom_response(_req: Request) -> Result<Response> {
    let response = http::Response::builder()
        .status(StatusCode::CREATED)
        .header(CONTENT_TYPE, "application/json")
        .header(LOCATION, "/resources/123")
        .body(Body::from(r#"{"id": 123, "status": "created"}"#))
        .map_err(|e| Error::InternalServerError(e.to_string()))?;

    Ok(Response::new(response))
}
# let _ = custom_response;
```

The body is toxi's own `Body`: `Body::from` takes bytes, a `String`, a
`&'static str` or a `Vec<u8>`, and `Body::empty()` is no body at all.

## Template Responses

When using the template engine, you can render templates directly as responses:

```rust
use std::sync::Arc;
use toxi::prelude::*;
use toxi_template::{Context, TemplateEngine};

async fn template_handler(State(engine): State<Arc<TemplateEngine>>) -> Result<Response> {
    let mut context = Context::new();
    context.set("name", "Toxi");
    engine
        .render_response("index", &context)
        .map_err(|e| Error::InternalServerError(e.to_string()))
}
# let _ = template_handler;
```

The engine goes in router state (`Arc<TemplateEngine>`), loaded once at
startup.

## Error Responses

Toxi provides various error response types that automatically map to appropriate HTTP status codes:

```rust
# use toxi::prelude::*;
# fn resource_exists() -> bool { true } fn valid_input() -> bool { true }
# fn authenticated() -> bool { true } fn authorized() -> bool { true }
# fn conflict_exists() -> bool { false } fn validation_fails() -> bool { false }
# fn rate_limited() -> bool { false } fn service_unavailable() -> bool { false }
async fn error_example(_req: Request) -> Result<Response> {
    // This will return a 404 Not Found
    if !resource_exists() {
        return Err(Error::NotFound("No such resource".to_string()));
    }
    
    // This will return a 400 Bad Request
    if !valid_input() {
        return Err(Error::BadRequest("Invalid input".to_string()));
    }
    
    // This will return a 401 Unauthorized
    if !authenticated() {
        return Err(Error::Unauthorized("Authentication required".to_string()));
    }
    
    // This will return a 403 Forbidden
    if !authorized() {
        return Err(Error::Forbidden("Access denied".to_string()));
    }
    
    // This will return a 409 Conflict
    if conflict_exists() {
        return Err(Error::Conflict("Resource conflict".to_string()));
    }
    
    // This will return a 422 Unprocessable Entity
    if validation_fails() {
        return Err(Error::Validation("Validation failed".to_string()));
    }
    
    // This will return a 429 Too Many Requests
    if rate_limited() {
        return Err(Error::RateLimited("Slow down".to_string()));
    }
    
    // This will return a 503 Service Unavailable
    if service_unavailable() {
        return Err(Error::ServiceUnavailable("Service temporarily unavailable".to_string()));
    }
    
    // Success response
    Ok(toxi::json_response!({ "status": "success" }))
}
# let _ = error_example;
```

## Response Headers

Any response built with the helpers can take more headers through
`headers_mut`:

```rust
# use toxi::prelude::*;
use http::header::{HeaderValue, CACHE_CONTROL};

async fn cached_response(_req: Request) -> Result<Response> {
    let mut response = Response::json(serde_json::json!({ "data": "cached" }));
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("public, max-age=3600"));
    Ok(response)
}
# let _ = cached_response;
```

## Streaming Responses

A body that is already bytes goes out in one write with a content-length,
which is nearly every response. A body still being produced is framed as it
arrives, with the head on the wire before the first chunk is asked for, so a
handler that sends and then waits reaches the client immediately.

### Server-sent events

```rust
# use toxi::prelude::*;
# use std::time::Duration;
async fn progress(_req: Request) -> Result<Response> {
    let (tx, body) = Body::channel();

    tokio::spawn(async move {
        for step in 0..100 {
            if tx.send(format!("data: {step}\n\n")).await.is_err() {
                return; // the client went away
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });

    Ok(Response::event_stream(body))
}
# let _ = progress;
```

`Response::event_stream` sets `cache-control: no-cache` and
`x-accel-buffering: no` as well as the content type. Without that second
header nginx holds every event until the stream ends, and an event stream
behind a default proxy delivers nothing.

### Any other stream

```rust
# use toxi::prelude::*;
# use futures::StreamExt;
# struct Row;
# async fn query_rows() -> impl futures::Stream<Item = std::io::Result<Row>> + Unpin { futures::stream::empty() }
# fn to_csv_line(_r: &Row) -> String { String::new() }
async fn export(_req: Request) -> Result<Response> {
    let (tx, body) = Body::channel();

    tokio::spawn(async move {
        let mut rows = query_rows().await;
        while let Some(row) = rows.next().await {
            match row {
                Ok(row) => {
                    if tx.send(to_csv_line(&row)).await.is_err() {
                        return;
                    }
                }
                Err(e) => return tx.abort(BodyError::new(e)).await,
            }
        }
    });

    Ok(Response::stream("text/csv", body))
}
# let _ = export;
```

The channel is bounded. A client that stops reading stops the producer
rather than letting the whole export queue up in memory: the producer waits
once 16 chunks are queued. `channel_with_depth` chooses the queue depth when
the default does not suit.

`try_send` is the non-blocking form, and `is_closed` says whether the
client is still there.

### From an existing stream

When you already have a `Stream`, hand it over directly:

```rust
# use toxi::prelude::*;
# fn demo(rows: impl futures::Stream<Item = std::io::Result<String>> + Send + Sync + 'static) -> Result<Response> {
Ok(Response::stream("application/x-ndjson", Body::from_stream(rows)))
# }
```

An `Err` item ends the body as a failure, the same way `abort` does.

### Ending a stream as a failure

A response whose status line has already gone out cannot be turned into a
500. `BodySender::abort` and `Body::fail` end the body as a failure instead:
the chunked terminator is withheld and the connection is closed, so the
client sees a truncated transfer rather than a complete one. `curl` exits
18 rather than 0.

That distinction matters for anything a consumer will treat as a complete
dataset. A half-written export that ends cleanly is worse than one that
visibly breaks.

### HTTP/1.0

A 1.0 peer cannot read chunk framing, so the bytes go out raw and the
connection closes to delimit them. Nothing in your handler changes.

## Summary

The Response API in Toxi is designed to be intuitive and flexible:

- Use `Response::json()`, `Response::html()`, and `Response::text()` for the most common response types
- Use `Response::ok()` and `Response::no_content()` for empty responses
- Use the template engine's `render_response()` method for server-side rendering
- Use `with_status` and `headers_mut` to adjust a helper-built response
- Handle errors with appropriate `Error` variants that map to correct HTTP status codes
- Fall back to manual response construction for complex scenarios

This approach provides both convenience for common use cases and flexibility for advanced scenarios.