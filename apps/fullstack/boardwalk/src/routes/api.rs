//! The REST half. The read handlers return `AnyResult<Response>`, so `?`
//! works on sqlx and io errors with no conversion written anywhere.

use std::sync::Arc;

use toxi::db::Database;
use toxi::prelude::*;
use toxi::AnyResult;

use crate::auth::require_user;
use crate::error::{BoardError, BoardResult};
use crate::state::{now_ms, AppState};
use crate::throttle::{self, ClientIp};

#[derive(Deserialize)]
pub struct NewBoard {
    pub name: String,
}

#[derive(Deserialize)]
pub struct NewNote {
    pub body: String,
}

async fn count(st: &AppState, sql: &str, id: Option<i64>) -> BoardResult<i64> {
    let mut q = toxi::db::query(sql);
    if let Some(id) = id {
        q = q.bind(id);
    }
    Ok(st.db.fetch_one_sql(q).await?.map(|r| r.get::<i64, _>("n")).unwrap_or(0))
}

pub async fn health(State(st): State<Arc<AppState>>) -> AnyResult<Response> {
    let db_ok = st.db.ping().await.is_ok();
    let body = json!({
        "status": if db_ok { "ok" } else { "degraded" },
        "database": db_ok,
        "uptime_s": st.started.elapsed().as_secs(),
        "websockets": st.hub.connection_count().await,
    });
    if db_ok {
        Ok(Response::json(body))
    } else {
        Err(Error::ServiceUnavailable(body.to_string()))?
    }
}

pub async fn list_boards(State(st): State<Arc<AppState>>) -> AnyResult<Response> {
    let rows = st
        .db
        .fetch_all_sql(toxi::db::query(
            "SELECT id, name, created_at FROM boards ORDER BY id DESC LIMIT 200",
        ))
        .await?;
    let boards: Vec<_> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<i64, _>("id"),
                "name": r.get::<String, _>("name"),
                "created_at": r.get::<i64, _>("created_at"),
            })
        })
        .collect();
    Ok(Response::json(json!({ "boards": boards })))
}

pub async fn create_board(
    State(st): State<Arc<AppState>>,
    ip: ClientIp,
    cookies: Cookies,
    Json(body): Json<NewBoard>,
) -> BoardResult<Response> {
    throttle::check(&st.writes, &ip, "write").await?;
    let user = require_user(&st, &cookies).await?;
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > st.limits.name_len {
        return Err(BoardError::Invalid(format!(
            "a board name is 1 to {} characters",
            st.limits.name_len
        )));
    }
    if count(&st, "SELECT count(*) AS n FROM boards", None).await? >= st.limits.max_boards {
        return Err(BoardError::Full("no room for more boards until tonight's reset".into()));
    }
    let row = st
        .db
        .fetch_one_sql(
            toxi::db::query(
                "INSERT INTO boards (owner_id, name, created_at) VALUES (?, ?, ?) RETURNING id",
            )
            .bind(user.id)
            .bind(name.to_string())
            .bind(now_ms()),
        )
        .await?;
    let id = row.map(|r| r.get::<i64, _>("id")).unwrap_or_default();
    Ok(Response::json(json!({ "id": id, "name": name })))
}

pub async fn list_notes(
    State(st): State<Arc<AppState>>,
    Path(board_id): Path<i64>,
) -> AnyResult<Response> {
    let rows = st
        .db
        .fetch_all_sql(
            toxi::db::query(
                "SELECT id, author, body, created_at FROM notes \
                 WHERE board_id = ? ORDER BY id ASC LIMIT 500",
            )
            .bind(board_id),
        )
        .await?;
    let notes: Vec<_> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<i64, _>("id"),
                "author": r.get::<String, _>("author"),
                "body": r.get::<String, _>("body"),
                "created_at": r.get::<i64, _>("created_at"),
            })
        })
        .collect();
    Ok(Response::json(json!({ "board_id": board_id, "notes": notes })))
}

pub async fn create_note(
    State(st): State<Arc<AppState>>,
    ip: ClientIp,
    cookies: Cookies,
    Path(board_id): Path<i64>,
    Json(body): Json<NewNote>,
) -> BoardResult<Response> {
    throttle::check(&st.writes, &ip, "write").await?;
    let user = require_user(&st, &cookies).await?;
    let text = body.body.trim();
    if text.is_empty() || text.chars().count() > st.limits.note_len {
        return Err(BoardError::Invalid(format!(
            "a note is 1 to {} characters",
            st.limits.note_len
        )));
    }
    if count(&st, "SELECT count(*) AS n FROM boards WHERE id = ?", Some(board_id)).await? == 0 {
        return Err(BoardError::Missing("board"));
    }
    let on_board = count(&st, "SELECT count(*) AS n FROM notes WHERE board_id = ?", Some(board_id)).await?;
    if on_board >= st.limits.max_notes_per_board {
        return Err(BoardError::Full("this board is full until tonight's reset".into()));
    }

    let at = now_ms();
    let row = st
        .db
        .fetch_one_sql(
            toxi::db::query(
                "INSERT INTO notes (board_id, user_id, author, body, created_at) \
                 VALUES (?, ?, ?, ?, ?) RETURNING id",
            )
            .bind(board_id)
            .bind(user.id)
            .bind(user.username.clone())
            .bind(text.to_string())
            .bind(at),
        )
        .await?;
    let id = row.map(|r| r.get::<i64, _>("id")).unwrap_or_default();

    let note = json!({ "id": id, "author": user.username, "body": text, "created_at": at });
    crate::routes::ws::publish(&st, board_id, json!({ "type": "note", "note": note })).await;
    Ok(Response::json(note))
}

/// Only the author can take a note down.
pub async fn delete_note(
    State(st): State<Arc<AppState>>,
    cookies: Cookies,
    Path(note_id): Path<i64>,
) -> BoardResult<Response> {
    let user = require_user(&st, &cookies).await?;
    let row = st
        .db
        .fetch_one_sql(
            toxi::db::query("SELECT board_id FROM notes WHERE id = ? AND user_id = ?")
                .bind(note_id)
                .bind(user.id),
        )
        .await?
        .ok_or(BoardError::Missing("note of yours"))?;
    let board_id = row.get::<i64, _>("board_id");
    st.db
        .execute_sql(toxi::db::query("DELETE FROM notes WHERE id = ?").bind(note_id))
        .await?;
    crate::routes::ws::publish(&st, board_id, json!({ "type": "deleted", "id": note_id })).await;
    Ok(Response::json(json!({ "deleted": note_id })))
}

/// Reads the whole body and answers with its length. For the probes.
pub async fn echo(RawBody(raw): RawBody<Vec<u8>>) -> AnyResult<Response> {
    Ok(Response::json(json!({ "bytes": raw.len() })))
}

/// Fails on purpose, to show what a 500 looks like to a client.
pub async fn boom() -> AnyResult<Response> {
    let _ = std::fs::read_to_string("/etc/boardwalk/secret-config-that-is-not-there")?;
    Ok(Response::ok())
}
