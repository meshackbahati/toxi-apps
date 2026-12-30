//! Three sockets, on purpose.
//!
//! `/ws/board/:id` is the framework's own socket from `on_upgrade_socket`.
//! `/ws/raw/:id` takes the tungstenite stream underneath and splits it.
//! `/ws/push/:id` only ever sends, the shape of a notification feed.

use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{Sink, SinkExt, Stream, StreamExt};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::broadcast::Receiver;
use toxi::prelude::*;
use toxi::realtime::websocket::{Message as HubMessage, WebSocketConnection};
use toxi::ws::{Message as Frame, UpgradedSocket, WebSocketConfig, WsError};
use toxi::AnyResult;

use crate::auth::current_user;
use crate::state::AppState;

const SAY_LEN: usize = 280;
const SAY_GAP: Duration = Duration::from_millis(500);

// tungstenite allows 64 MB messages by default; nothing here needs that
fn small_frames() -> Option<WebSocketConfig> {
    Some(WebSocketConfig {
        max_message_size: Some(64 << 10),
        max_frame_size: Some(64 << 10),
        ..Default::default()
    })
}

fn room_of(board_id: i64) -> String {
    format!("board:{board_id}")
}

/// Push a JSON payload to everyone watching a board.
pub async fn publish(st: &AppState, board_id: i64, payload: serde_json::Value) {
    let _ = st
        .hub
        .room_manager()
        .broadcast_to_room(&room_of(board_id), HubMessage::json(payload), &st.hub)
        .await;
}

fn to_frame(msg: &HubMessage) -> Option<Frame> {
    match msg {
        HubMessage::Text { content } => Some(Frame::Text(content.to_string())),
        HubMessage::Json { data } => Some(Frame::Text(data.to_string())),
        HubMessage::Binary { data } => Some(Frame::Binary(data.to_vec())),
        HubMessage::Ping => Some(Frame::Ping(Vec::new())),
        HubMessage::Pong => Some(Frame::Pong(Vec::new())),
        HubMessage::Close => None,
    }
}

async fn room_for_one_more(st: &AppState) -> Result<()> {
    if st.hub.connection_count().await >= st.limits.max_sockets {
        return Err(Error::ServiceUnavailable("too many live connections, try again soon".into()));
    }
    Ok(())
}

/// Register with the hub and join the board's room.
pub(crate) async fn enrol(st: &AppState, board_id: i64) -> (String, Receiver<HubMessage>) {
    let (conn, sub) = WebSocketConnection::with_capacity(None, 256);
    let rx = sub.into_inner();
    let conn = Arc::new(conn);
    let id = conn.id.clone();
    st.hub.add_connection(conn).await;
    let _ = st.hub.room_manager().join_room(&room_of(board_id), id.clone()).await;
    (id, rx)
}

pub async fn board_socket(
    State(st): State<Arc<AppState>>,
    cookies: Cookies,
    Path(board_id): Path<i64>,
    ws: WebSocketUpgrade,
) -> AnyResult<Response> {
    room_for_one_more(&st).await?;
    // only a signed-in socket may talk; anyone may listen
    let who = current_user(&st, &cookies).await?.map(|u| u.username);
    Ok(ws.on_upgrade_socket_with(small_frames(), move |socket, _ext| async move {
        framework_pump(st, board_id, who, socket).await;
    }))
}

/// What the select! produces, so the borrow of `socket` ends before the
/// arm body sends on it.
enum Next {
    Out(std::result::Result<HubMessage, RecvError>),
    In(Option<std::result::Result<Frame, WsError>>),
}

async fn framework_pump(st: Arc<AppState>, board_id: i64, who: Option<String>, mut socket: UpgradedSocket) {
    let (id, mut rx) = enrol(&st, board_id).await;
    let hello = json!({ "type": "hello", "id": id, "board": board_id, "path": "framework" });
    let mut last_say = Instant::now() - SAY_GAP;
    let mut open = socket.send(Frame::Text(hello.to_string())).await.is_ok();

    while open {
        let next = tokio::select! {
            out = rx.recv() => Next::Out(out),
            inc = socket.recv() => Next::In(inc),
        };
        open = match next {
            Next::Out(Ok(msg)) => match to_frame(&msg) {
                Some(frame) => socket.send(frame).await.is_ok(),
                None => false,
            },
            Next::Out(Err(RecvError::Lagged(n))) => {
                let note = json!({ "type": "lagged", "dropped": n });
                socket.send(Frame::Text(note.to_string())).await.is_ok()
            }
            Next::Out(Err(RecvError::Closed)) => false,
            Next::In(Some(Ok(Frame::Text(text)))) => {
                let reply = handle_text(&st, board_id, who.as_deref(), &text, &mut last_say).await;
                match reply {
                    Some(r) => socket.send(Frame::Text(r.to_string())).await.is_ok(),
                    None => true,
                }
            }
            Next::In(Some(Ok(Frame::Ping(p)))) => socket.send(Frame::Pong(p)).await.is_ok(),
            Next::In(Some(Ok(Frame::Close(_)))) | Next::In(None) => false,
            Next::In(Some(Ok(_))) => true,
            Next::In(Some(Err(e))) => {
                log::debug!("socket {id}: {e}");
                false
            }
        };
    }
    st.hub.remove_connection(&id).await;
}

/// `echo` answers the sender, `say` goes to the whole board.
async fn handle_text(
    st: &AppState,
    board_id: i64,
    who: Option<&str>,
    text: &str,
    last_say: &mut Instant,
) -> Option<serde_json::Value> {
    let error = |m: &str| Some(json!({ "type": "error", "message": m }));
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return error("send JSON");
    };
    match value.get("type").and_then(|v| v.as_str()) {
        Some("echo") => Some(value),
        Some("say") => {
            let Some(who) = who else { return error("sign in to talk") };
            if last_say.elapsed() < SAY_GAP {
                return error("slow down");
            }
            *last_say = Instant::now();
            let body: String = value
                .get("body")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .chars()
                .take(SAY_LEN)
                .collect();
            publish(st, board_id, json!({ "type": "say", "from": who, "body": body })).await;
            None
        }
        _ => error("unknown type"),
    }
}

/// Never reads, only pushes.
pub async fn push_socket(
    State(st): State<Arc<AppState>>,
    Path(board_id): Path<i64>,
    ws: WebSocketUpgrade,
) -> AnyResult<Response> {
    room_for_one_more(&st).await?;
    Ok(ws.on_upgrade_socket_with(small_frames(), move |mut socket, _ext| async move {
        let (id, mut rx) = enrol(&st, board_id).await;
        let hello = json!({ "type": "hello", "path": "push", "id": id });
        let _ = socket.send(Frame::Text(hello.to_string())).await;
        while let Ok(msg) = rx.recv().await {
            let Some(frame) = to_frame(&msg) else { break };
            if socket.send(frame).await.is_err() {
                break;
            }
        }
        st.hub.remove_connection(&id).await;
    }))
}

/// The same feed on the tungstenite stream, split into halves.
pub async fn raw_socket(
    State(st): State<Arc<AppState>>,
    Path(board_id): Path<i64>,
    ws: WebSocketUpgrade,
) -> AnyResult<Response> {
    room_for_one_more(&st).await?;
    Ok(ws.on_upgrade_socket_with(small_frames(), move |socket, _ext| async move {
        if let Err(e) = raw_pump(st, board_id, socket.into_inner()).await {
            log::debug!("raw socket on board {board_id} ended: {e}");
        }
    }))
}

async fn raw_pump<S>(st: Arc<AppState>, board_id: i64, socket: S) -> std::result::Result<(), WsError>
where
    S: Stream<Item = std::result::Result<Frame, WsError>> + Sink<Frame, Error = WsError> + Unpin,
{
    let (id, mut rx) = enrol(&st, board_id).await;
    let (mut sink, mut stream) = socket.split();
    let hello = json!({ "type": "hello", "id": id, "board": board_id, "path": "raw" });
    let result = async {
        sink.send(Frame::Text(hello.to_string())).await?;
        loop {
            tokio::select! {
                out = rx.recv() => match out {
                    Ok(msg) => match to_frame(&msg) {
                        Some(frame) => sink.send(frame).await?,
                        None => break,
                    },
                    Err(RecvError::Lagged(n)) => {
                        let note = json!({ "type": "lagged", "dropped": n });
                        sink.send(Frame::Text(note.to_string())).await?;
                    }
                    Err(RecvError::Closed) => break,
                },
                inc = stream.next() => match inc {
                    // echoes text back to the sender only
                    Some(Ok(Frame::Text(t))) => sink.send(Frame::Text(t)).await?,
                    Some(Ok(Frame::Ping(p))) => sink.send(Frame::Pong(p)).await?,
                    Some(Ok(Frame::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(e)) => return Err(e),
                },
            }
        }
        Ok(())
    }
    .await;
    st.hub.remove_connection(&id).await;
    result
}
