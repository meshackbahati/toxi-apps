# Responses

In Toxi, responses are how you send data back to clients. The framework provides multiple ways to create responses, from simple text to complex HTML templates.

## Basic Response Types

Toxi provides several convenience methods on the `Response` type to create different kinds of responses:

### JSON Responses

The most common response type for APIs is JSON:

```rust,ignore
use toxi::prelude::*;

async fn api_handler(_req: Request) -> Result<Response> {
    let data = json!({
        "message": "Hello, World!",
        "status": "success"
    });
    
    Ok(Response::json(data))
}
```

### HTML Responses

For server-rendered content, you can create HTML responses:

```rust,ignore
async fn home_page(_req: Request) -> Result<Response> {
    Ok(Response::html("<h1>Welcome to Toxi!</h1>".to_string()))
}
```

### Text Responses

For plain text responses:

```rust,ignore
async fn plain_text_handler(_req: Request) -> Result<Response> {
    Ok(Response::text("This is plain text"))
}
```

### Empty Responses

Sometimes you just need to return an empty response with a specific status:

```rust,ignore
async fn empty_ok(_req: Request) -> Result<Response> {
    Ok(Response::ok()) // 200 OK
}

async fn no_content(_req: Request) -> Result<Response> {
    Ok(Response::no_content()) // 204 No Content
}
```

## Using the Response Utilities

While the direct methods on `Response` are preferred, you can also use the response utilities:

```rust,ignore
use toxi::response;

async fn alternative_json(_req: Request) -> Result<Response> {
    Ok(json_response!({ "data": "value" }))
}

async fn alternative_html(_req: Request) -> Result<Response> {
    Ok(Response::html("<p>Alternative HTML</p>".to_string()))
}
```

## Custom Responses

For more control, you can create custom responses with specific headers and status codes:

```rust,ignore
use hyper::header::{CONTENT_TYPE, LOCATION};
use http::StatusCode;

async fn custom_response(_req: Request) -> Result<Response> {
    use http_body_util::Full;
    use bytes::Bytes;
    
    let mut response = hyper::Response::builder()
        .status(StatusCode::CREATED)
        .header(CONTENT_TYPE, "application/json")
        .header(LOCATION, "/resources/123")
        .body(Full::new(Bytes::from(r#"{"id": 123, "status": "created"}"#)))
        .map_err(|e| Error::InternalServerError(e.to_string()))?;
    
    Ok(response)
}
```

## Template Responses

When using the template engine, you can render templates directly as responses:

```rust,ignore
use toxi::prelude::*;
use toxi_template::{TemplateContext, TemplateEngine};

async fn template_handler(
    State(engine): State<TemplateEngine>,
    TemplateContext(mut context): TemplateContext,
) -> Result<Response> {
    context.set("name", "Toxi");
    let response = engine.render_response("index", &context)?;
    Ok(response)
}
```

## Error Responses

Toxi provides various error response types that automatically map to appropriate HTTP status codes:

```rust,ignore
async fn error_example(_req: Request) -> Result<Response> {
    // This will return a 404 Not Found
    if !resource_exists() {
        return Err(Error::NotFound);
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
        return Err(Error::RateLimited);
    }
    
    // This will return a 503 Service Unavailable
    if service_unavailable() {
        return Err(Error::ServiceUnavailable("Service temporarily unavailable".to_string()));
    }
    
    // Success response
    Ok(json_response!({ "status": "success" }))
}
```

## Response Headers

You can also add custom headers to your responses. While the direct Response methods don't expose headers directly, you can create custom responses when needed:

```rust,ignore
use hyper::header::{HeaderMap, HeaderValue, CACHE_CONTROL};

async fn cached_response(_req: Request) -> Result<Response> {
    use http_body_util::Full;
    use bytes::Bytes;
    
    let mut response = hyper::Response::builder()
        .status(http::StatusCode::OK)
        .header(CONTENT_TYPE, "application/json")
        .header(CACHE_CONTROL, "public, max-age=3600")
        .body(Full::new(Bytes::from(r#"{"data": "cached"}"#)))
        .map_err(|e| Error::InternalServerError(e.to_string()))?;
    
    Ok(response)
}
```

## Streaming Responses

A body that is already bytes goes out in one write with a content-length,
which is nearly every response. A body still being produced is framed as it
arrives, with the head on the wire before the first chunk is asked for, so a
handler that sends and then waits reaches the client immediately.

### Server-sent events

```rust,ignore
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
```

`Response::event_stream` sets `cache-control: no-cache` and
`x-accel-buffering: no` as well as the content type. Without that second
header nginx holds every event until the stream ends, and an event stream
behind a default proxy delivers nothing.

### Any other stream

```rust,ignore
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
```

The channel is bounded. A client that stops reading stops the producer
rather than letting the whole export queue up in memory: an abandoned 1 GB
firehose stops after about 16 MB has been produced. `channel_with_depth`
chooses the queue depth when the default does not suit.

`try_send` is the non-blocking form, and `is_closed` says whether the
client is still there.

### From an existing stream

When you already have a `Stream`, hand it over directly:

```rust,ignore
Ok(Response::stream("application/x-ndjson", Body::from_stream(rows)))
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
- Handle errors with appropriate `Error` variants that map to correct HTTP status codes
- Fall back to manual response construction for complex scenarios

This approach provides both convenience for common use cases and flexibility for advanced scenarios.