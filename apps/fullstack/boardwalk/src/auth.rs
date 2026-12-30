//! Accounts and sessions. Handlers return `Result<Response, BoardError>`.

use std::sync::Arc;

use toxi::auth::{hash_password, verify_password_or_dummy};
use toxi::db::Database;
use toxi::prelude::*;
use toxi::security::secure_token;

use crate::error::{BoardError, BoardResult};
use crate::state::{now_ms, AppState};
use crate::throttle::{self, ClientIp};

#[derive(Deserialize)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

pub struct User {
    pub id: i64,
    pub username: String,
}

const DAY_MS: i64 = 86_400_000;

/// Who the session cookie belongs to, if anyone.
pub async fn current_user(st: &AppState, cookies: &Cookies) -> BoardResult<Option<User>> {
    let Some(token) = cookies.get("bw_session") else {
        return Ok(None);
    };
    let oldest = now_ms() - st.limits.session_days * DAY_MS;
    let row = st
        .db
        .fetch_one_sql(
            toxi::db::query(
                "SELECT u.id AS id, u.username AS username FROM sessions s \
                 JOIN users u ON u.id = s.user_id WHERE s.token = ? AND s.created_at > ?",
            )
            .bind(token.clone())
            .bind(oldest),
        )
        .await?;
    Ok(row.map(|r| User {
        id: r.get::<i64, _>("id"),
        username: r.get::<String, _>("username"),
    }))
}

pub async fn require_user(st: &AppState, cookies: &Cookies) -> BoardResult<User> {
    current_user(st, cookies).await?.ok_or(BoardError::NotSignedIn)
}

fn valid_name(name: &str) -> bool {
    (3..=24).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

// argon2 is deliberately slow; keep it off the async workers
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> toxi::auth::Result<T> + Send + 'static,
) -> BoardResult<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| BoardError::Hash(e.to_string()))?
        .map_err(|e| BoardError::Hash(e.to_string()))
}

pub async fn register(
    State(st): State<Arc<AppState>>,
    ip: ClientIp,
    Json(body): Json<Credentials>,
) -> BoardResult<Response> {
    throttle::check(&st.auth, &ip, "register").await?;
    if !valid_name(&body.username) {
        return Err(BoardError::Invalid(
            "a name is 3 to 24 characters: a-z, 0-9, _ and -".into(),
        ));
    }
    if !(8..=128).contains(&body.password.len()) {
        return Err(BoardError::Invalid("a password is 8 to 128 characters".into()));
    }
    let users = st
        .db
        .fetch_one_sql(toxi::db::query("SELECT count(*) AS n FROM users"))
        .await?
        .map(|r| r.get::<i64, _>("n"))
        .unwrap_or(0);
    if users >= st.limits.max_users {
        return Err(BoardError::Full("the demo is full until tonight's reset".into()));
    }

    let password = body.password.clone();
    let hash = blocking(move || hash_password(&password)).await?;
    let row = st
        .db
        .fetch_one_sql(
            toxi::db::query(
                "INSERT INTO users (username, pass_hash, created_at) VALUES (?, ?, ?) RETURNING id",
            )
            .bind(body.username.clone())
            .bind(hash)
            .bind(now_ms()),
        )
        .await
        .map_err(|e| {
            let text = e.to_string();
            if text.contains("duplicate key") || text.contains("UNIQUE") {
                BoardError::NameTaken
            } else {
                BoardError::Db(e)
            }
        })?;
    let id = row.map(|r| r.get::<i64, _>("id")).unwrap_or_default();
    Ok(Response::json(json!({ "id": id, "username": body.username })))
}

pub async fn login(
    State(st): State<Arc<AppState>>,
    ip: ClientIp,
    Json(body): Json<Credentials>,
) -> BoardResult<Response> {
    throttle::check(&st.auth, &ip, "login").await?;
    let row = st
        .db
        .fetch_one_sql(
            toxi::db::query("SELECT id, pass_hash FROM users WHERE username = ?")
                .bind(body.username.clone()),
        )
        .await?;

    // the dummy keeps "no such user" as slow as "wrong password"
    let stored = row.as_ref().map(|r| r.get::<String, _>("pass_hash"));
    let password = body.password.clone();
    let ok = blocking(move || verify_password_or_dummy(&password, stored.as_deref())).await?;
    if !ok {
        return Err(BoardError::BadCredentials);
    }

    let user_id = row.map(|r| r.get::<i64, _>("id")).unwrap_or_default();
    let token = secure_token(24);
    st.db
        .execute_sql(
            toxi::db::query("INSERT INTO sessions (token, user_id, created_at) VALUES (?, ?, ?)")
                .bind(token.clone())
                .bind(user_id)
                .bind(now_ms()),
        )
        .await?;

    let mut res = Response::json(json!({ "id": user_id, "username": body.username }));
    let secure = if st.limits.secure_cookie { "; Secure" } else { "" };
    let max_age = st.limits.session_days * 86_400;
    set_cookie(
        &mut res,
        &format!("bw_session={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}"),
    );
    Ok(res)
}

pub async fn logout(State(st): State<Arc<AppState>>, cookies: Cookies) -> BoardResult<Response> {
    if let Some(token) = cookies.get("bw_session") {
        st.db
            .execute_sql(toxi::db::query("DELETE FROM sessions WHERE token = ?").bind(token.clone()))
            .await?;
    }
    let mut res = Response::json(json!({ "ok": true }));
    set_cookie(&mut res, "bw_session=; Path=/; Max-Age=0");
    Ok(res)
}

pub async fn me(State(st): State<Arc<AppState>>, cookies: Cookies) -> BoardResult<Response> {
    let user = require_user(&st, &cookies).await?;
    Ok(Response::json(json!({ "id": user.id, "username": user.username })))
}

fn set_cookie(res: &mut Response, value: &str) {
    if let Ok(header) = http::HeaderValue::from_str(value) {
        res.headers_mut().insert(http::header::SET_COOKIE, header);
    }
}
