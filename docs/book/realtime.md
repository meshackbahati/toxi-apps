# Real-time Features

Toxi has three ways to push data to a browser: WebSockets, server-sent
events (SSE), and an in-process pub/sub bus that either of them can read
from.

The pieces come from two crates. `toxi-core` does the HTTP side: the
`WebSocketUpgrade` extractor, the `WebSocket` frame type, and
`Response::event_stream` for SSE. `toxi-realtime` keeps track of what is
connected: a `WebSocketManager` with rooms and per-user sends, a `PubSub`
of named channels, and `SseEvent` for the SSE wire format.

## Enabling it

```toml
[dependencies]
toxi = { version = "4", features = ["realtime", "ws"] }
tokio = { version = "1", features = ["full"] }
serde_json = "1"
```

`realtime` brings in `toxi-realtime` as `toxi::realtime`. `ws` turns on
frame handling in `toxi-core`, which gives you `toxi::ws::WebSocket` and
`WebSocketUpgrade::on_upgrade_socket`. `features = ["full"]` includes both.
`toxi-realtime` has no feature flags of its own.

`toxi::prelude::*` brings in `WebSocketUpgrade`, `WebSocketManager`,
`Body` and `BodySender`. `serde_json` is only needed for the `json!` values
the examples pass around.

## A whole program

A chat room over WebSocket, plus an SSE feed of announcements. Anyone can
`POST /announce`; the text goes to every chat socket and to every
`EventSource` listening on `/events`.

```rust,no_run
use std::sync::Arc;
use toxi::prelude::*;
use toxi::realtime::{Message, PubSub, RealtimeError, Received, SseConfig, SseEvent};

#[derive(Clone)]
struct AppState {
    sockets: Arc<WebSocketManager>,
    bus: Arc<PubSub>,
}

#[derive(Deserialize)]
struct Who {
    name: String,
}

async fn chat(
    ws: WebSocketUpgrade,
    Query(who): Query<Who>,
    State(state): State<AppState>,
) -> Response {
    let manager = state.sockets.clone();

    ws.on_upgrade_socket(move |mut socket, _extensions| async move {
        let (conn, mut sub) = manager.connect(Some(who.name.clone())).await;
        let rooms = manager.room_manager();
        rooms.join_room("lobby", conn.id.clone()).await.ok();

        loop {
            tokio::select! {
                incoming = socket.recv() => match incoming {
                    Some(Ok(toxi::ws::Message::Text(text))) => {
                        let line = Message::text(format!("{}: {text}", who.name));
                        rooms.broadcast_to_room("lobby", line, &manager).await.ok();
                    }
                    Some(Ok(toxi::ws::Message::Close(_))) | Some(Err(_)) | None => break,
                    Some(Ok(_)) => {}
                },
                outgoing = sub.recv() => match outgoing {
                    Ok(Received::Message(msg)) => {
                        let Ok(frame) = msg.to_ws_message() else { continue };
                        // a push, not a reply, so write it now
                        if socket.send(frame).await.is_err() || socket.flush().await.is_err() {
                            break;
                        }
                    }
                    Ok(Received::Lagged { count }) => {
                        eprintln!("{} missed {count} messages", who.name);
                    }
                    Err(_) => break,
                },
            }
        }

        manager.remove_connection(&conn.id).await;
    })
}

async fn events(State(state): State<AppState>) -> Response {
    let mut sub = state.bus.subscribe("announcements").await;
    let (tx, body) = Body::channel();
    let keep_alive = SseConfig::default().keep_alive;

    tokio::spawn(async move {
        let mut ping = tokio::time::interval(keep_alive);
        loop {
            let chunk = tokio::select! {
                got = sub.recv() => match got {
                    Ok(event) => SseEvent::new(event.data["text"].as_str().unwrap_or_default())
                        .event("announcement")
                        .id(event.id)
                        .to_sse_string(),
                    Err(RealtimeError::Lagged(_)) => continue,
                    Err(_) => break,
                },
                // a comment line; also how we notice the client left
                _ = ping.tick() => ": ping\n\n".to_string(),
            };
            if tx.send(chunk).await.is_err() {
                break;
            }
        }
    });

    Response::event_stream(body)
}

#[derive(Deserialize)]
struct Announce {
    text: String,
}

async fn announce(State(state): State<AppState>, Json(a): Json<Announce>) -> AnyResult<Response> {
    let listeners = state
        .bus
        .publish_message("announcements", json!({ "text": a.text }))
        .await?;
    // PartialSend only means some socket was already closing
    state.sockets.broadcast(Message::text(format!("** {}", a.text))).await.ok();
    Ok(Response::json_val(json!({ "sse_listeners": listeners })))
}

#[tokio::main]
async fn main() -> Result<()> {
    let state = AppState {
        sockets: Arc::new(WebSocketManager::new()),
        bus: Arc::new(PubSub::new()),
    };

    let mut router = Router::new();
    router.get("/ws", chat);
    router.get("/events", events);
    router.post("/announce", announce);
    router.with_state(state);

    Server::new(router).listen("127.0.0.1:3000").await
}
```

The browser side:

```javascript
const ws = new WebSocket('ws://localhost:3000/ws?name=alice');
ws.onmessage = (e) => console.log(e.data);
ws.onopen = () => ws.send('hello');

const es = new EventSource('/events');
es.addEventListener('announcement', (e) => console.log(e.data));
```

The rest of the chapter takes these pieces one at a time.

## WebSocket endpoints

`WebSocketUpgrade` is an extractor. It succeeds when the request carries
`Upgrade: websocket` (in any case) and a `Sec-WebSocket-Key`, and answers
400 otherwise. `on_upgrade_socket` returns the `101 Switching Protocols`
response at once and spawns a task that runs your closure with the socket
once the handshake is done. The closure also gets the request's
extensions.

```rust,no_run
use toxi::prelude::*;
use toxi::ws::Message;

async fn echo(ws: WebSocketUpgrade) -> Response {
    ws.on_upgrade_socket(|mut socket, _extensions| async move {
        while let Some(Ok(msg)) = socket.recv().await {
            match msg {
                Message::Text(_) | Message::Binary(_) => {
                    if socket.send(msg).await.is_err() {
                        break;
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut router = Router::new();
    router.get("/echo", echo);
    Server::new(router).listen("127.0.0.1:3000").await
}
```

`toxi::ws::Message` is tungstenite's frame type, re-exported, so
`Message::Text("hi".into())`, `msg.is_text()` and `msg.is_close()` work as
usual.

The socket's methods:

| Method | Does |
|---|---|
| `recv()` | The next frame, or `None` once the connection is done |
| `send(msg)` | Sends a frame |
| `flush()` | Writes queued frames now |
| `close()` | Sends a close frame and flushes |
| `get_mut()` / `into_inner()` | The `tokio_tungstenite` stream underneath |

Until the first `recv`, every `send` is written straight away, so a socket
that only pushes works as you would expect. After that, sends are queued
and written when the next `recv` is about to wait for input, which is what
lets one wakeup answer a pipelined client. When you send something that
is not a reply to what you just read (a broadcast arriving from elsewhere,
as in the chat above), call `flush()` after it.

To change frame and message size limits, pass a `WebSocketConfig` to
`on_upgrade_socket_with`:

```rust,no_run
use toxi::prelude::*;
use toxi::ws::WebSocketConfig;

async fn uploads(ws: WebSocketUpgrade) -> Response {
    let mut config = WebSocketConfig::default();
    config.max_message_size = Some(1 << 20);

    ws.on_upgrade_socket_with(Some(config), |mut socket, _extensions| async move {
        while let Some(Ok(_frame)) = socket.recv().await {}
    })
}
# fn main() {}
```

### Authenticate before the upgrade

Once the 101 has gone out there is no HTTP response left to send, so a
rejection after that point has to be a close frame. Check credentials in
the handler, before calling `on_upgrade_socket`, and return an error
instead:

```rust,no_run
use toxi::prelude::*;

#[derive(Deserialize)]
struct Ticket {
    token: String,
}

async fn private(ws: WebSocketUpgrade, Query(t): Query<Ticket>) -> Result<Response> {
    if t.token != "let-me-in" {
        return Err(Error::Unauthorized("bad token".into()));
    }
    Ok(ws.on_upgrade_socket(|mut socket, _extensions| async move {
        socket.send("welcome".into()).await.ok();
    }))
}
# fn main() {}
```

The handshake does not look at `Origin` or `Sec-WebSocket-Protocol`. Read
them in the handler if you need them.

### The raw connection

`on_upgrade` hands the closure the raw `hyper::upgrade::Upgraded` stream
instead of a `WebSocket`, for speaking some other protocol over the
upgraded connection. It is there without the `ws` feature too.

## Keeping track of connections

A socket task only knows its own socket. `WebSocketManager` is the
registry that lets code handling one request send to sockets opened by
others.

Each connection is two halves. `WebSocketConnection` is the sending half;
everything sent to it, by you, by `broadcast` or by `send_to_user`, comes
out of its `Subscription`, which your socket task reads and writes to the
client. `manager.connect(user_id)` makes both and registers the
connection:

```rust
use toxi::realtime::{Message, Received, WebSocketError, WebSocketManager};

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let manager = WebSocketManager::new();

let (alice, mut alice_sub) = manager.connect(Some("alice".into())).await;
let (_anon, mut anon_sub) = manager.connect(None).await;
assert_eq!(manager.connection_count().await, 2);

manager.broadcast(Message::text("everyone")).await?;
manager.send_to_user("alice", Message::text("just you")).await?;

match alice_sub.recv().await? {
    Received::Message(m) => assert_eq!(m.as_text(), Some("everyone")),
    Received::Lagged { count } => panic!("dropped {count}"),
}
match alice_sub.recv().await? {
    Received::Message(m) => assert_eq!(m.as_text(), Some("just you")),
    Received::Lagged { count } => panic!("dropped {count}"),
}
assert!(matches!(anon_sub.recv().await?, Received::Message(_)));

// nobody by that name
let err = manager.send_to_user("bob", Message::text("hi")).await.unwrap_err();
assert!(matches!(err, WebSocketError::UserNotConnected(_)));

manager.remove_connection(&alice.id).await;
assert_eq!(manager.connection_count().await, 1);
# Ok(())
# }
```

`connect` returns the connection as an `Arc<WebSocketConnection>`, with a
generated `id` and the `user_id` you gave it. One user can have several
connections (two tabs); `send_to_user` reaches all of them.

You can also build the pair yourself and register it, which is the same
thing in two steps:

```rust
use std::sync::Arc;
use toxi::realtime::{Message, WebSocketConnection, WebSocketManager};

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let manager = WebSocketManager::new();

let (conn, _sub) = WebSocketConnection::new(Some("u1".into()));
let conn = Arc::new(conn);
manager.add_connection(conn.clone()).await;

conn.send(Message::text("direct to this one"))?;
# Ok(())
# }
```

| Method | What it does |
|---|---|
| `connect(Option<String>)` | Make a connection and register it |
| `add_connection(Arc<WebSocketConnection>)` | Register one you made |
| `remove_connection(&str)` | Unregister by id and leave every room |
| `connection_count()` | How many are registered |
| `broadcast(Message)` | Send to every connection |
| `send_to_user(&str, Message)` | Send to every connection with that `user_id` |
| `room_manager()` | The `Arc<RoomManager>` |

Call `remove_connection` when the socket task ends, every time. A
connection left registered keeps being counted and keeps being sent to.

`WebSocketManager` is not `Clone`. Put it in an `Arc` in your router state.

### When sending fails

Sending never waits for the client. `send` returns once the message is in
the connection's buffer. It fails only when nobody is reading: once every
`Subscription` for that connection has been dropped, `send` returns
`WebSocketError::SendError`. That is how you notice a connection whose
socket task has exited.

```rust
use toxi::realtime::{Message, WebSocketError, WebSocketManager};

# #[tokio::main]
# async fn main() {
let manager = WebSocketManager::new();
let (_live, _live_sub) = manager.connect(None).await;
let (_gone, gone_sub) = manager.connect(None).await;
drop(gone_sub); // its socket task ended without removing it

let err = manager.broadcast(Message::text("hi")).await.unwrap_err();
assert!(matches!(err, WebSocketError::PartialSend { failed: 1 }));
# }
```

`broadcast` tries every connection, then reports how many failed.
`send_to_user` delivers to every live connection the user has; a connection
whose subscription is gone is removed from the manager and its rooms rather
than stopping the send, and `UserNotConnected` comes back only when no live
connection is left.

## Rooms

`RoomManager` maps a room name to a set of connection ids. Get it from the
manager, so `remove_connection` can clean up after you:

```rust
use toxi::realtime::{Message, Received, WebSocketError, WebSocketManager};

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let manager = WebSocketManager::new();
let rooms = manager.room_manager();

let (alice, mut alice_sub) = manager.connect(Some("alice".into())).await;
let (bob, _bob_sub) = manager.connect(Some("bob".into())).await;

rooms.join_room("lobby", alice.id.clone()).await?;
rooms.join_room("lobby", bob.id.clone()).await?;
assert_eq!(rooms.room_member_count("lobby").await, 2);

rooms.broadcast_to_room("lobby", Message::text("hello room"), &manager).await?;
assert!(matches!(alice_sub.recv().await?, Received::Message(_)));

rooms.leave_room("lobby", &alice.id).await?;
assert_eq!(rooms.get_room_members("lobby").await?, vec![bob.id.clone()]);

// the last one out removes the room
manager.remove_connection(&bob.id).await;
assert!(rooms.list_rooms().await.is_empty());
assert!(matches!(
    rooms.broadcast_to_room("lobby", Message::text("anyone?"), &manager).await,
    Err(WebSocketError::RoomNotFound)
));
# Ok(())
# }
```

`join_room` creates the room if it does not exist, and a room goes away
when its last member leaves. `broadcast_to_room` takes the manager as its
last argument, because the room only holds ids. It is best effort: unlike
`broadcast`, it does not report connections it could not reach.

## Messages

`toxi::realtime::Message` is what the registry carries: `Text`, `Json`,
`Binary`, `Ping`, `Pong` or `Close`. It is not the socket frame type
`toxi::ws::Message`; `to_ws_message` and `from_ws_message` convert between
them.

```rust
use serde_json::json;
use toxi::realtime::Message;

# fn main() -> Result<(), Box<dyn std::error::Error>> {
let text = Message::text("hello");
let data = Message::json(json!({ "content": "hello", "room": "lobby" }));

assert_eq!(text.as_text(), Some("hello"));
assert_eq!(data.as_text(), Some("hello")); // the "content" field

let frame: toxi::ws::Message = data.to_ws_message()?;
assert!(frame.is_text());

let back = Message::from_ws_message(frame)?;
assert!(matches!(back, Message::Json { .. }));
# Ok(())
# }
```

`Json` goes out as a text frame. Coming the other way, any text frame that
parses as JSON becomes `Message::Json`, even one the client meant as plain
text (`"42"` arrives as JSON), so read incoming text with `as_text` rather
than by matching on the variant. `as_text` gives back a `Text`, a JSON
string, or a JSON object's `content` field.

Payloads are reference counted, so broadcasting one message to many
connections does not copy it per connection.

## Slow clients

Each connection buffers `DEFAULT_CHANNEL_CAPACITY` (100) messages. A
client that falls further behind loses the oldest ones. The sender is
never blocked; instead the next `recv` on the subscription returns
`Received::Lagged { count }`, once per gap, and delivery carries on with
the oldest message still held:

```rust
use toxi::realtime::{Message, Received, WebSocketConnection};

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let (conn, mut sub) = WebSocketConnection::with_capacity(None, 4);

// twenty messages into four slots, nobody reading
for i in 0..20 {
    conn.send(Message::text(format!("m{i}")))?;
}

match sub.recv().await? {
    Received::Lagged { count } => assert_eq!(count, 16),
    Received::Message(m) => panic!("expected a gap, got {m:?}"),
}
match sub.recv().await? {
    Received::Message(m) => assert_eq!(m.as_text(), Some("m16")),
    other => panic!("{other:?}"),
}
assert_eq!(sub.missed(), 16);
# Ok(())
# }
```

A client that missed updates usually cannot rebuild its state from the next
one, so the usual answer to `Lagged` is to send a fresh snapshot. If only
the latest message matters (a live position, a price), use
`sub.next_message()`, which skips gaps for you and still counts them in
`missed()`.

Size the buffer for your largest burst, not your average rate:

```rust
use toxi::realtime::{WebSocketConnection, WebSocketManager, DEFAULT_CHANNEL_CAPACITY};

# #[tokio::main]
# async fn main() {
assert_eq!(DEFAULT_CHANNEL_CAPACITY, 100);

// every connection this manager opens
let manager = WebSocketManager::with_capacity(1024);
assert_eq!(manager.capacity(), 1024);

// or just one
let (_conn, _sub) = WebSocketConnection::with_capacity(Some("u1".into()), 1024);
# }
```

A capacity of zero is treated as one. `recv` returns
`WebSocketError::Closed` once every sender for the connection is gone,
which is the signal to end the socket task.

`sub.into_inner()` gives you the underlying
`tokio::sync::broadcast::Receiver<Message>` if you want it; a raw receiver
reports gaps as `RecvError::Lagged` instead.

## Server-sent events

SSE streams one way, server to browser, down a long-lived HTTP response.
The browser's `EventSource` reads it and reconnects on its own.

`SseEvent` produces the wire format:

```rust
use serde_json::json;
use toxi::realtime::SseEvent;

# fn main() -> Result<(), serde_json::Error> {
let tick = SseEvent::new("hello").id("1").event("tick").retry(3000);
assert_eq!(
    tick.to_sse_string(),
    "id: 1\nevent: tick\nretry: 3000\ndata: hello\n\n"
);

// one data: line per line of data
assert_eq!(SseEvent::new("a\nb").to_sse_string(), "data: a\ndata: b\n\n");

let payload = SseEvent::json(&json!({ "n": 1 }))?;
assert_eq!(payload.to_sse_string(), "data: {\"n\":1}\n\n");
# Ok(())
# }
```

`event` names the event type the browser listens for with
`addEventListener` (without one it is `message`), `id` is what the browser
sends back as `Last-Event-ID` when it reconnects, and `retry` tells it how
many milliseconds to wait before reconnecting.

`SseEvent` only formats. To send events, give `Response::event_stream` a
body. It sets `Content-Type: text/event-stream`, `Cache-Control: no-cache`
and `X-Accel-Buffering: no` (which stops nginx from buffering the stream).

### From a task: `Body::channel`

`Body::channel()` returns a `BodySender` and a `Body`. Spawn a task that
writes events into the sender and return the body:

```rust,no_run
use std::time::Duration;
use toxi::prelude::*;
use toxi::realtime::SseEvent;

async fn ticks() -> Response {
    let (tx, body) = Body::channel();

    tokio::spawn(async move {
        for n in 0u32.. {
            let event = SseEvent::new(format!("tick {n}")).event("tick").id(n.to_string());
            if tx.send(event.to_sse_string()).await.is_err() {
                break; // the client went away
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });

    Response::event_stream(body)
}
# fn main() {}
```

The channel is bounded, so a client that stops reading makes `send` wait
rather than piling events up in memory. `send` fails once the client has
disconnected, and that is the only way the task finds out. A task that
waits a long time between events (like the pub/sub feed in the whole
program) should also write a comment line such as `": ping\n\n"` now and
then, so it notices a departed client and so proxies do not close an idle
connection. `SseConfig::default()` holds a `keep_alive` of 30 seconds and
a `retry` of 3000 ms for you to use; nothing applies them for you.

### From a stream: `Body::from_stream`

If the events already come as a `Stream` of `Result`s, `Body::from_stream`
wraps it. An `Err` item ends the body as a failure.

```rust
use toxi::prelude::*;
use toxi::realtime::SseEvent;

fn countdown() -> Response {
    let events = (1..=3).rev().map(|n| {
        Ok::<_, std::io::Error>(SseEvent::new(n.to_string()).event("count").to_sse_string())
    });
    Response::event_stream(Body::from_stream(futures::stream::iter(events)))
}

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let res = countdown();
assert_eq!(res.headers()["content-type"], "text/event-stream");

let bytes = res.0.into_body().collect().await?.to_bytes();
assert_eq!(
    bytes,
    "event: count\ndata: 3\n\nevent: count\ndata: 2\n\nevent: count\ndata: 1\n\n"
);
# Ok(())
# }
```

## Pub/sub

`PubSub` is an in-process bus of named channels. Any part of the app can
publish; socket tasks and SSE tasks subscribe. Channels are created on
first use by `subscribe`, `publish` or `channel`.

```rust
use serde_json::json;
use toxi::realtime::{Event, PubSub};

# #[tokio::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
let bus = PubSub::new().with_capacity(256);

let mut sub = bus.subscribe("orders").await;

let reached = bus.publish("orders", Event::message("orders", json!({ "id": 7 }))).await?;
assert_eq!(reached, 1);

let event = sub.recv().await?;
assert_eq!(event.channel, "orders");
assert_eq!(event.data["id"], 7);

// nobody on this channel: not an error, the event is just gone
assert_eq!(bus.publish_message("audit", json!({})).await?, 0);

assert_eq!(bus.subscriber_count("orders").await, Some(1));
assert_eq!(bus.subscriber_count("nowhere").await, None);
# Ok(())
# }
```

Subscribe before you publish. An event sent to a channel with no
subscribers is not kept for one that arrives later; `publish` returns
`Ok(0)`. Check the count if a channel with no listeners matters to you.

An `Event` carries an `id` (a fresh UUID), an `event_type`, the `channel`
name, a JSON `data` payload and a `timestamp` in Unix seconds.
`Event::message`, `Event::notification` and `Event::update` are
shorthands; `Event::new` takes the type, the channel and the data:

```rust
use serde_json::json;
use toxi::realtime::{Event, EventType};

# fn main() -> Result<(), serde_json::Error> {
let event = Event::new(EventType::Custom("deploy".into()), "ops", json!({ "version": "1.4.2" }));
assert_eq!(event.channel, "ops");
assert!(!event.id.is_empty());

let wire = event.to_json()?;
assert!(wire.contains("\"channel\":\"ops\""));
# Ok(())
# }
```

`publish_message(channel, data)` is `publish` with an `Event::message` on
that channel. `publish` refuses an event whose own `channel` differs from
the channel it is published to, with `RealtimeError::ChannelMismatch`;
nothing is sent and no channel is created.

```rust
use toxi::realtime::{Event, PubSub, RealtimeError};

# #[tokio::main]
# async fn main() {
let pubsub = PubSub::new();
let event = Event::message("ops", serde_json::json!({}));
let err = pubsub.publish("billing", event).await.unwrap_err();
assert!(matches!(err, RealtimeError::ChannelMismatch { .. }));
# }
```

A subscriber that falls behind its channel's buffer (100 events unless
`with_capacity` said otherwise, set when the channel is created) gets
`Err(RealtimeError::Lagged(n))` from `recv`. Unlike the WebSocket
`Subscription`, the gap comes back as an error, but it is recoverable: the
next `recv` returns the oldest event still held. `RealtimeError::Disconnected`
means the channel is gone.

```rust
use toxi::realtime::{RealtimeError, Subscriber};

async fn drain(mut sub: Subscriber) {
    loop {
        match sub.recv().await {
            Ok(event) => println!("{}", event.data),
            Err(RealtimeError::Lagged(n)) => eprintln!("skipped {n}"),
            Err(_) => break,
        }
    }
}
# fn main() { let _ = drain; }
```

`remove_channel` forgets a channel. Its subscribers see `Disconnected` once
nothing else holds the channel.

## Gotchas

- Everything here lives in one process. Two instances behind a load
  balancer do not see each other's connections or events, and nothing is
  persisted. Put Redis or NATS between instances if you run more than one.
- Call `remove_connection` when a socket task ends, or the connection stays
  registered and `broadcast` starts returning `PartialSend`.
- Authenticate before `on_upgrade_socket`; afterwards you can only close
  the socket.
- After the first `recv`, socket sends are batched until the next `recv`.
  Call `flush()` after a push that is not a reply.
- `PubSub` does not queue for late subscribers: `publish` to an empty
  channel returns `Ok(0)` and the event is dropped.
- Lag is `Received::Lagged` on a WebSocket `Subscription` but
  `Err(RealtimeError::Lagged)` on a `PubSub` subscriber.
- Text frames that parse as JSON arrive as `Message::Json`; read them with
  `as_text`.
- An SSE task finds out the client left only when a `send` fails. Send
  keep-alive comments if events can be far apart.
