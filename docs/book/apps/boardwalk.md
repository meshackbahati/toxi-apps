# Boardwalk: a live note board

Boardwalk is a shared sticky-note board. People sign up, post notes and
images to a board, and everyone looking at that board sees them appear
over a WebSocket.

- Live demo: <https://boardwalk.rust-toxi.dev>
- Code: [apps/fullstack/boardwalk](https://github.com/meshackbahati/toxi-apps/tree/main/apps/fullstack/boardwalk)

## What it shows

- Accounts with `toxi-auth` password hashing and cookie sessions.
- Hand-written SQL through `toxi-db` that runs unchanged on SQLite and
  PostgreSQL.
- WebSockets three ways (feature `ws`): the framework socket from
  `on_upgrade_socket_with`, the tungstenite stream underneath, and a
  send-only feed, all fanned out through `toxi-realtime` rooms.
- Image uploads streamed to disk with the `Multipart` extractor (feature
  `multipart`), checked by their first bytes, and served back with
  `StaticFiles`.
- An app error type with one `From` impl, next to `AnyResult` for
  foreign errors.
- HTTP/1.1, HTTP/2 cleartext, TLS with ALPN through `SecureServer`, and
  HTTP/3 through `Http3Server` (feature `http3`).

## Run it locally

```bash
cd apps/fullstack/boardwalk
cargo run
```

It uses SQLite by default. Open <http://localhost:9750>, register a name,
open the Welcome board in two windows and post in one. Set `DATABASE_URL`
to a Postgres URL to use Postgres instead.

The app's [GUIDE.md](https://github.com/meshackbahati/toxi-apps/blob/main/apps/fullstack/boardwalk/GUIDE.md)
covers TLS and HTTP/3, every endpoint, and the probe scripts.
