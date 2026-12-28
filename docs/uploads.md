# File uploads

`multipart/form-data`, streamed field by field. An upload is never held
whole unless the handler asks for it.

```toml
[dependencies]
toxi = { version = "4", features = ["multipart"] }
# or on the crate directly
toxi-core = { version = "4", features = ["multipart"] }
```

## Reading an upload

Fields arrive one at a time, and a field's bytes arrive in chunks:

```rust,no_run
# use toxi_core::multipart::Multipart;
# use toxi_core::{Error, Request, Response, Result};
# use serde_json::json;
async fn upload(mut req: Request) -> Result<Response> {
    let mut form = Multipart::from_body(&mut req)?;

    while let Some(field) = form.next_field().await? {
        match field.name() {
            Some("title") => {
                let title = field.text().await?;
                // ...
            }
            Some("file") => {
                let path = field.save_in("/var/uploads").await?;
                // ...
            }
            _ => {}
        }
    }

    Ok(Response::ok())
}
```

`next_field` returns fields in the order they were sent, and a field must
be consumed before the next one is read. That is what keeps the upload
streaming rather than buffered.

## Getting at the bytes

Four ways, in increasing order of how much memory they cost:

- `save_in(dir)` streams straight to disk under a name derived from the
  client's, and never holds the file in memory.
- `save_to(path)` does the same with a path you chose.
- `chunk()` hands you one piece at a time, for anything you want to process
  as it arrives: a checksum, a parser, an upload to object storage.
- `text()` and `bytes()` collect the whole field, inside a visible bound.

`name`, `file_name`, `content_type`, `headers`, `index` and `bytes_read`
describe the field without consuming it.

## File names are untrusted

`file_name()` is the raw string the client sent. It can contain `..`, an
absolute path, a null byte or a name that means something to your
filesystem and nothing to you. It is documented as untrusted and you should
treat it that way.

`safe_file_name()` reduces it to something that can only name a file.
`save_in` uses that, refuses a field whose name leaves nothing usable, and
then checks the result is still inside the
directory it was given, so a crafted name cannot escape.

If you build a path yourself, do the same two things.

## Limits

The server's `with_body_limit` governs the request as a whole and is
counted as the body streams, so a chunked upload that declares no length is
still held to it. That is usually the smaller limit and the one that
matters.

On top of it, `Limits` bounds the parts:

| | default | why |
|---|---|---|
| `max_fields` | 1000 | a body of a hundred thousand empty parts is cheap to send and expensive to parse |
| `max_field_size` | 1 MiB | a field with no filename, collected with `text` or `bytes` |
| `max_file_size` | 32 MiB | a field with a filename |

```rust,no_run
# use toxi_core::multipart::{Limits, Multipart};
# fn demo(mut req: toxi_core::Request) -> toxi_core::Result<()> {
let limits = Limits { max_file_size: 256 * 1024 * 1024, ..Default::default() };
let mut form = Multipart::from_body_with(&mut req, limits)?;
# Ok(()) }
```

The file figure is a ceiling, not an allocation. With `save_in` or `chunk`
nothing near it is ever in memory.

## A complete handler

```rust,no_run
# use toxi_core::multipart::Multipart;
# use toxi_core::{Error, Request, Response, Result};
# use serde_json::json;
async fn avatar(mut req: Request) -> Result<Response> {
    let mut form = Multipart::from_body(&mut req)?;
    let mut saved = None;

    while let Some(field) = form.next_field().await? {
        if field.name() != Some("avatar") {
            continue;
        }
        match field.content_type() {
            Some("image/png") | Some("image/jpeg") => {}
            _ => return Err(Error::BadRequest("png or jpeg only".into())),
        }
        saved = Some(field.save_in("/var/uploads/avatars").await?);
    }

    match saved {
        Some(path) => Ok(Response::json(json!({ "path": path }))),
        None => Err(Error::BadRequest("no avatar field".into())),
    }
}
```

Note the content type is checked before the file is written, not after. A
declared content type is still the client's word, so validate the bytes too
if the file is going anywhere that will execute or render it.
