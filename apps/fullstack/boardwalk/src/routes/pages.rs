use std::sync::Arc;

use toxi::db::Database;
use toxi::prelude::*;
use toxi::template::Context as Ctx;

use crate::auth::current_user;
use crate::error::{BoardError, BoardResult};
use crate::state::AppState;

fn base(ctx: &mut Ctx, st: &AppState, who: Option<String>) {
    ctx.set("signed_in", who.is_some());
    ctx.set("username", who.unwrap_or_default());
    ctx.set("demo", st.limits.demo);
}

pub async fn home(State(st): State<Arc<AppState>>, cookies: Cookies) -> BoardResult<Response> {
    let rows = st
        .db
        .fetch_all_sql(toxi::db::query("SELECT id, name FROM boards ORDER BY id ASC LIMIT 100"))
        .await?;
    let boards: Vec<_> = rows
        .iter()
        .map(|r| json!({ "id": r.get::<i64, _>("id"), "name": r.get::<String, _>("name") }))
        .collect();

    let who = current_user(&st, &cookies).await?.map(|u| u.username);
    let mut ctx = Ctx::new();
    ctx.set("title", "Boardwalk");
    ctx.set("boards", boards);
    base(&mut ctx, &st, who);
    Ok(Response::html(st.templates.render("home.html", &ctx)?))
}

pub async fn board_page(
    State(st): State<Arc<AppState>>,
    cookies: Cookies,
    Path(board_id): Path<i64>,
) -> BoardResult<Response> {
    let board = st
        .db
        .fetch_one_sql(toxi::db::query("SELECT id, name FROM boards WHERE id = ?").bind(board_id))
        .await?
        .ok_or(BoardError::Missing("board"))?;

    let rows = st
        .db
        .fetch_all_sql(
            toxi::db::query(
                "SELECT id, author, body FROM notes WHERE board_id = ? ORDER BY id ASC LIMIT 500",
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
            })
        })
        .collect();

    let who = current_user(&st, &cookies).await?.map(|u| u.username);
    let mut ctx = Ctx::new();
    ctx.set("title", board.get::<String, _>("name"));
    ctx.set("board_id", board_id);
    ctx.set("notes", notes);
    base(&mut ctx, &st, who);
    Ok(Response::html(st.templates.render("board.html", &ctx)?))
}
