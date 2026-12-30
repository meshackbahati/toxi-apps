# boardwalk, Guide

A shared sticky-note board. Accounts and sessions, a REST API over SQLite
or PostgreSQL, notes and uploads pushed to everyone on the board over a
WebSocket, images served back as static files, and HTTP/1.1, HTTP/2, TLS
and HTTP/3 listeners.

Live demo: <https://boardwalk.rust-toxi.dev>

Shows `toxi-db` (one set of SQL for SQLite and Postgres), `toxi-auth`
password hashing, `toxi-realtime` rooms, the `ws` and `multipart`
features, `StaticFiles` from `toxi-template`, `SecureServer` and, with the
`http3` feature, `Http3Server`.

## Run

SQLite, nothing to install:

```bash
cd apps/fullstack/boardwalk
cargo run
```

Open <http://localhost:9750>, register a name, open the Welcome board in
two windows and post.

Postgres instead:

```bash
DATABASE_URL=postgres://board:board@127.0.0.1:5432/board cargo run
```

TLS and HTTP/3 come up when there is a certificate. The key has to be
PKCS#8, which is what this writes:

```bash
mkdir -p certs
openssl req -x509 -newkey rsa:2048 -nodes -keyout certs/key.pem \
  -out certs/cert.pem -days 30 -subj "/CN=localhost"
cargo run --features http3
```

| Port | What |
|---|---|
| 9750 | HTTP/1.1 |
| 9751 | HTTP/1.1 and HTTP/2 cleartext |
| 9752 | TLS over TCP, ALPN h2 and http/1.1; HTTP/3 over UDP with `--features http3` |

| Variable | Default | Meaning |
|---|---|---|
| `DATABASE_URL` | `sqlite://boardwalk.db?mode=rwc` | SQLite or Postgres |
| `BW_HOST` | `127.0.0.1` | listen address |
| `BW_PORT`, `BW_H2_PORT`, `BW_TLS_PORT` | 9750, 9751, 9752 | ports |
| `BW_SKIP_H2`, `BW_SKIP_TLS` | `0` | `1` leaves that listener off |
| `BW_CERT`, `BW_KEY` | `certs/cert.pem`, `certs/key.pem` | TLS files |
| `BW_ROOT` | the crate directory | where `templates/` and `static/` are |
| `BW_UPLOADS` | `$BW_ROOT/uploads` | where uploads go |
| `BW_SECURE_COOKIE` | `0` | `1` marks the session cookie `Secure` |
| `BW_DEMO` | `0` | `1` is the public demo profile, below |

## Try it

```bash
curl -c jar -H 'content-type: application/json' \
  -d '{"username":"ada","password":"correct-horse"}' localhost:9750/api/register
curl -c jar -H 'content-type: application/json' \
  -d '{"username":"ada","password":"correct-horse"}' localhost:9750/api/login
curl -b jar -H 'content-type: application/json' -d '{"body":"hello"}' \
  localhost:9750/api/boards/1/notes
curl -b jar -F file=@cat.png localhost:9750/api/boards/1/upload
curl localhost:9750/api/boards/1/notes
```

```
GET    /                       board list
GET    /board/:id              one board
GET    /healthz                database ping, uptime, live sockets
POST   /api/register           {username, password}
POST   /api/login              sets the bw_session cookie
POST   /api/logout
GET    /api/me
GET    /api/boards
POST   /api/boards             {name}
GET    /api/boards/:id/notes
POST   /api/boards/:id/notes   {body}, pushed to the board's sockets
DELETE /api/notes/:id          your own notes only
GET    /api/boards/:id/files
POST   /api/boards/:id/upload  multipart, png, jpeg, gif or webp
GET    /ws/board/:id           the framework socket: on_upgrade_socket
GET    /ws/raw/:id             the tungstenite stream underneath, split
GET    /ws/push/:id            send only
GET    /static/*path, /files/*path
```

A socket gets `note`, `deleted` and `upload` messages as they happen.
Send `{"type":"echo"}` to get it back, or `{"type":"say","body":"..."}`
when signed in to reach everyone on the board.

## Test

```bash
cargo test
```

The tests drive the router on SQLite in a temp directory. Set
`BW_TEST_DB` to a Postgres URL to run the same flow there too.

`clients/` and `scripts/` hold the probes used while building it, all
plain Python 3 and bash: WebSocket fan-out and slow readers
(`clients/ws_probes.py`), aborted and oversized requests
(`clients/http_probes.py`), a soak with RSS sampling (`clients/soak.sh`),
connection bursts, graceful shutdown under an upload, and a headless
Chrome driver over the DevTools protocol. Each says how to run it at the
top. `BW_BIN` points the scripts at a built binary.

## Errors

Handlers that fail with a status of their own return
`Result<Response, BoardError>`, and one `From<BoardError> for toxi::Error`
in `src/error.rs` picks the status. Handlers whose errors are foreign
(sqlx, io) return `AnyResult<Response>` and use `?` directly; those come
out as a 500.

## The demo profile

`BW_DEMO=1` caps users, boards, notes per board and uploads, limits
uploads to 2 MB, limits writes to 30 a minute and sign-ins to 10 a minute
per client, caps live sockets, turns off the `/api/echo` and `/api/boom`
probes, and wipes everything at 03:00 UTC (`BW_RESET_UTC_HOUR`).

## Structure

```
src/main.rs           wiring
src/config.rs         settings and limits
src/schema.rs         tables, the seed board, the nightly wipe
src/auth.rs           accounts and sessions
src/listeners.rs      h2c, TLS and HTTP/3
src/routes/           REST, pages, uploads, sockets
templates/, static/   the pages
clients/, scripts/    probes and soak scripts
```

## Docker

```bash
docker build -t boardwalk apps/fullstack/boardwalk
docker run -p 9750:9750 boardwalk
```
