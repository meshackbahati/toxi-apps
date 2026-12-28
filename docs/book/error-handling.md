# Error Handling and Diagnostics

Great DX comes from precise errors and predictable behavior.

## Error layers

Use distinct error types per layer:

- transport errors (HTTP/extractor)
- auth errors
- domain validation errors
- persistence errors
- external integration errors

## Public API error design

Out of the box, every `toxi::Error` answers with its status and a body of
the form `{"error": "message"}`. If clients need more than that, a
practical error payload is:

```json
{
  "error": {
    "code": "validation_failed",
    "message": "email is invalid",
    "details": {"field": "email"}
  }
}
```

Build it with `Response::json(...).with_status(...)` in the handler, or
in a middleware that maps errors on the way out.

Guidelines:

- stable `code` values for machines
- human-readable `message`
- optional structured `details`

## Mapping typed errors to status codes

Recommended map, with the `toxi::Error` variant that answers with each:

- malformed input -> 400 (`BadRequest`)
- validation -> 422 (`Validation`)
- unauthenticated -> 401 (`Unauthorized`)
- unauthorized -> 403 (`Forbidden`)
- not found -> 404 (`NotFound`)
- conflict -> 409 (`Conflict`)
- rate limited -> 429 (`RateLimited`)
- dependency failure -> 502/503 (`ServiceUnavailable` for 503, `Error::with_status` for anything else)
- internal -> 500 (`InternalServerError`, or `Error::internal(err)` to keep the source)

A domain error type of your own gets the same mapping from one
`impl From<MyError> for toxi::Error`, and a handler can then return
`Result<Response, MyError>` directly.

## Logging and tracing

- include request ID in all error logs
- include domain entity IDs where safe
- avoid leaking secrets or tokens
- log root cause once; propagate typed context upward

## Macro diagnostics

For `toxi-macros` derive errors:

- keep model fields explicit
- use supported attribute forms
- rely on compile-time diagnostics for incorrect types/attributes

## Migration safety diagnostics

Before a migration rollout:

- run parity checks for response and error shape
- run DB constraint violation scenarios
- verify not-found and authorization edge cases

## Error detail in development

Error responses are JSON whatever the request asked for. A 4xx carries
its message, since the client is the one who has to act on it. A 5xx
carries only the status reason (`{"error": "Internal Server Error"}`):
the detail goes to the log, not to the client.

For local work, `TOXI_ENV=development` puts the full message back into 5xx
bodies:

```bash
# 5xx bodies include the error message
TOXI_ENV=development cargo run
```

With `TOXI_ENV` unset, or set to anything else, the app runs as production:

```bash
# 5xx bodies say only the status, nothing about the cause
TOXI_ENV=production cargo run
```

The variable is read once, at the first error, not per request.
