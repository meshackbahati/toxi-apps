//! Image upload on the framework's multipart extractor. The stored name
//! and its extension come from the bytes, never from the client.

use std::sync::Arc;

use tokio::io::AsyncWriteExt;
use toxi::db::Database;
use toxi::multipart::Multipart;
use toxi::prelude::*;
use toxi::security::secure_token;
use toxi::AnyResult;

use crate::auth::require_user;
use crate::error::BoardError;
use crate::state::{now_ms, AppState};
use crate::throttle::{self, ClientIp};

/// png, jpeg, gif or webp, by magic number.
pub fn sniff(head: &[u8]) -> Option<&'static str> {
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        Some("gif")
    } else if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

pub async fn upload(
    State(st): State<Arc<AppState>>,
    ip: ClientIp,
    cookies: Cookies,
    Path(board_id): Path<i64>,
    mut form: Multipart,
) -> AnyResult<Response> {
    throttle::check(&st.writes, &ip, "write").await?;
    let user = require_user(&st, &cookies).await?;

    let stored_count = st
        .db
        .fetch_one_sql(toxi::db::query("SELECT count(*) AS n FROM uploads"))
        .await?
        .map(|r| r.get::<i64, _>("n"))
        .unwrap_or(0);
    if stored_count >= st.limits.max_uploads {
        return Err(BoardError::Full("no room for more files until tonight's reset".into()).into());
    }

    let mut field = loop {
        match form.next_field().await? {
            Some(f) if f.file_name().is_some() => break f,
            Some(_) => continue,
            None => return Err(BoardError::Invalid("no file in the form".into()).into()),
        }
    };
    let original: String = field.file_name().unwrap_or("image").chars().take(80).collect();

    // stream to a temp name, check the first bytes, rename at the end
    let tmp = format!("{}/.part-{}", st.upload_dir, secure_token(16));
    let mut out = tokio::fs::File::create(&tmp).await?;
    let mut kind = None;
    let mut bytes = 0usize;
    let result: Result<()> = async {
        while let Some(chunk) = field.chunk().await? {
            if kind.is_none() {
                kind = sniff(&chunk);
                if kind.is_none() {
                    return Err(BoardError::Invalid("png, jpeg, gif or webp only".into()).into());
                }
            }
            bytes += chunk.len();
            if bytes > st.limits.upload_bytes {
                return Err(BoardError::Invalid(format!(
                    "files are capped at {} KB",
                    st.limits.upload_bytes / 1024
                ))
                .into());
            }
            out.write_all(&chunk).await.map_err(BoardError::Io)?;
        }
        out.flush().await.map_err(BoardError::Io)?;
        Ok(())
    }
    .await;
    if let Err(e) = result {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(e.into());
    }
    let Some(ext) = kind else {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(BoardError::Invalid("the file was empty".into()).into());
    };

    let stored = format!("{}-{}.{ext}", now_ms(), &secure_token(16)[..10]);
    tokio::fs::rename(&tmp, format!("{}/{}", st.upload_dir, stored)).await?;

    st.db
        .execute_sql(
            toxi::db::query(
                "INSERT INTO uploads (board_id, user_id, original, stored, bytes, created_at) \
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(board_id)
            .bind(user.id)
            .bind(original.clone())
            .bind(stored.clone())
            .bind(bytes as i64)
            .bind(now_ms()),
        )
        .await?;

    let url = format!("/files/{stored}");
    let msg = json!({ "type": "upload", "url": url, "name": original, "author": user.username });
    crate::routes::ws::publish(&st, board_id, msg).await;
    Ok(Response::json(json!({ "url": url, "name": original, "bytes": bytes })))
}

pub async fn list_uploads(
    State(st): State<Arc<AppState>>,
    Path(board_id): Path<i64>,
) -> AnyResult<Response> {
    let rows = st
        .db
        .fetch_all_sql(
            toxi::db::query(
                "SELECT stored, original FROM uploads WHERE board_id = ? ORDER BY id DESC LIMIT 50",
            )
            .bind(board_id),
        )
        .await?;
    let files: Vec<_> = rows
        .iter()
        .map(|r| {
            json!({
                "url": format!("/files/{}", r.get::<String, _>("stored")),
                "name": r.get::<String, _>("original"),
            })
        })
        .collect();
    Ok(Response::json(json!({ "files": files })))
}
