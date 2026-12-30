//! Through the router, on SQLite in a temp dir. Set BW_TEST_DB to a
//! Postgres URL to run the same flow there too.

use std::sync::Arc;

use toxi::prelude::*;
use toxi_testing::{test_router, TestRequest, TestResponse};

use crate::config::{Limits, Settings};
use crate::state::AppState;

fn settings(db_url: String, tag: &str) -> Settings {
    let dir = std::env::temp_dir().join(format!("boardwalk-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let db_url = db_url.replace("{dir}", dir.to_str().unwrap());
    Settings {
        db_url,
        root: env!("CARGO_MANIFEST_DIR").to_string(),
        uploads: dir.join("uploads").to_string_lossy().into_owned(),
        host: "127.0.0.1".into(),
        port: 0,
        h2_port: 0,
        tls_port: 0,
        h3_port: 0,
        workers: 1,
        skip_h2: true,
        skip_tls: true,
        cert: String::new(),
        key: String::new(),
        limits: Limits::new(true),
    }
}

async fn sqlite(tag: &str) -> Arc<AppState> {
    crate::boot(&settings("sqlite://{dir}/t.db?mode=rwc".into(), tag), 4).await.unwrap()
}

struct Client {
    st: Arc<AppState>,
    cookie: Option<String>,
    ip: String,
}

impl Client {
    fn new(st: &Arc<AppState>, ip: &str) -> Self {
        Self { st: st.clone(), cookie: None, ip: ip.into() }
    }

    async fn send(&mut self, mut req: TestRequest) -> Result<TestResponse> {
        req = req.header("x-forwarded-for", self.ip.clone());
        if let Some(c) = &self.cookie {
            req = req.header("cookie", c.clone());
        }
        let mut server = test_router(crate::routes::build(self.st.clone()));
        let res = TestResponse::from_toxi_response(server.call(req.build_toxi()).await?).await;
        if let Some(set) = res.header("set-cookie") {
            self.cookie = Some(set.split(';').next().unwrap().to_string());
        }
        Ok(res)
    }

    async fn sign_up(&mut self, name: &str) {
        let creds = json!({ "username": name, "password": "correct-horse" });
        self.send(TestRequest::post("/api/register").json(&creds)).await.unwrap();
        self.send(TestRequest::post("/api/login").json(&creds)).await.unwrap();
    }
}

fn status(r: Result<TestResponse>) -> u16 {
    match r {
        Ok(res) => res.status().as_u16(),
        Err(e) => e.status_code().as_u16(),
    }
}

fn multipart(name: &str, bytes: &[u8]) -> (String, Vec<u8>) {
    let b = "XbOuNdArY";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={b}"), body)
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

async fn full_flow(st: Arc<AppState>) {
    let mut ada = Client::new(&st, "10.0.0.1");
    let mut bob = Client::new(&st, "10.0.0.2");

    assert_eq!(status(ada.send(TestRequest::get("/healthz")).await), 200);
    assert_eq!(status(ada.send(TestRequest::post("/api/boards").json(&json!({"name": "x"}))).await), 401);

    ada.sign_up("ada").await;
    assert!(ada.cookie.is_some());
    assert_eq!(status(ada.send(TestRequest::get("/api/me")).await), 200);

    let board = ada.send(TestRequest::post("/api/boards").json(&json!({"name": "plans"}))).await.unwrap();
    let id = board.json::<serde_json::Value>().unwrap()["id"].as_i64().unwrap();

    // a listener on the board hears the note
    let (_conn, mut rx) = crate::routes::ws::enrol(&st, id).await;
    let note = ada
        .send(TestRequest::post(format!("/api/boards/{id}/notes")).json(&json!({"body": "<b>hi</b>"})))
        .await
        .unwrap();
    let note_id = note.json::<serde_json::Value>().unwrap()["id"].as_i64().unwrap();
    let pushed = tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv()).await.unwrap().unwrap();
    assert!(format!("{pushed:?}").contains("<b>hi</b>"));

    // the page escapes what the note says
    let page = ada.send(TestRequest::get(format!("/board/{id}"))).await.unwrap().text().unwrap();
    assert!(page.contains("&lt;b&gt;hi&lt;/b&gt;"));

    let (ct, body) = multipart("cat.png", PNG);
    let up = ada
        .send(TestRequest::post(format!("/api/boards/{id}/upload")).header("content-type", ct).body(body))
        .await
        .unwrap();
    let url = up.json::<serde_json::Value>().unwrap()["url"].as_str().unwrap().to_string();
    assert!(url.ends_with(".png"));
    let served = ada.send(TestRequest::get(url)).await.unwrap();
    assert_eq!(served.header("content-type"), Some("image/png"));

    let (ct, body) = multipart("evil.png", b"<script>alert(1)</script>");
    let bad = ada.send(TestRequest::post(format!("/api/boards/{id}/upload")).header("content-type", ct).body(body)).await;
    assert_eq!(status(bad), 422);

    bob.sign_up("bob").await;
    assert_eq!(status(bob.send(TestRequest::delete(format!("/api/notes/{note_id}"))).await), 404);
    assert_eq!(status(ada.send(TestRequest::delete(format!("/api/notes/{note_id}"))).await), 200);

    crate::schema::wipe(&st).await.unwrap();
    assert_eq!(status(ada.send(TestRequest::get("/api/me")).await), 401);
    let boards = ada.send(TestRequest::get("/api/boards")).await.unwrap();
    assert_eq!(boards.json::<serde_json::Value>().unwrap()["boards"][0]["name"], "Welcome");
}

#[tokio::test]
async fn sign_in_post_upload_and_wipe_on_sqlite() {
    full_flow(sqlite("flow").await).await;
}

#[tokio::test]
async fn sign_in_post_upload_and_wipe_on_postgres() {
    let Ok(url) = std::env::var("BW_TEST_DB") else {
        eprintln!("BW_TEST_DB not set, skipping");
        return;
    };
    let st = crate::boot(&settings(url, "pg"), 4).await.unwrap();
    crate::schema::wipe(&st).await.unwrap();
    full_flow(st).await;
}

#[tokio::test]
async fn names_are_checked_and_signups_are_rate_limited() {
    let st = sqlite("limits").await;
    let mut c = Client::new(&st, "10.0.0.9");
    let bad = json!({ "username": "Not Valid!", "password": "correct-horse" });
    assert_eq!(status(c.send(TestRequest::post("/api/register").json(&bad)).await), 422);

    let mut last = 0;
    for i in 0..(st.limits.auth_per_minute + 1) {
        let creds = json!({ "username": format!("user{i}"), "password": "short" });
        last = status(c.send(TestRequest::post("/api/register").json(&creds)).await);
    }
    assert_eq!(last, 429);
}

#[test]
fn image_sniffing() {
    use crate::routes::upload::sniff;
    assert_eq!(sniff(PNG), Some("png"));
    assert_eq!(sniff(b"\xFF\xD8\xFF\xE0"), Some("jpg"));
    assert_eq!(sniff(b"GIF89a.."), Some("gif"));
    assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
    assert_eq!(sniff(b"<svg xmlns="), None);
}

#[test]
fn the_wipe_lands_on_the_hour() {
    assert_eq!(crate::schema::secs_until(3, 0), 3 * 3600);
    assert_eq!(crate::schema::secs_until(3, 3 * 3600), 86_400);
    assert_eq!(crate::schema::secs_until(3, 4 * 3600), 23 * 3600);
}
