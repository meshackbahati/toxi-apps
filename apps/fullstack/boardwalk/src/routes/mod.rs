pub mod api;
pub mod pages;
pub mod upload;
pub mod ws;

use std::sync::Arc;

use toxi::prelude::*;

use crate::auth;
use crate::state::AppState;

pub fn build(st: Arc<AppState>) -> Router {
    let mut router = Router::new();
    router.with_state(st.clone());

    router.get("/", pages::home);
    router.get("/board/:id", pages::board_page);

    router.get("/healthz", api::health);
    router.post("/api/register", auth::register);
    router.post("/api/login", auth::login);
    router.post("/api/logout", auth::logout);
    router.get("/api/me", auth::me);
    router.get("/api/boards", api::list_boards);
    router.post("/api/boards", api::create_board);
    router.get("/api/boards/:id/notes", api::list_notes);
    router.post("/api/boards/:id/notes", api::create_note);
    router.delete("/api/notes/:id", api::delete_note);
    router.get("/api/boards/:id/files", upload::list_uploads);
    router.post("/api/boards/:id/upload", upload::upload);
    if st.limits.probes {
        router.post("/api/echo", api::echo);
        router.get("/api/boom", api::boom);
    }

    router.get("/ws/board/:id", ws::board_socket);
    router.get("/ws/raw/:id", ws::raw_socket);
    router.get("/ws/push/:id", ws::push_socket);

    let assets = Arc::new(st.assets.clone());
    router.get("/static/*path", move |req: Request| {
        let assets = assets.clone();
        async move { assets.serve(req).await }
    });
    let uploads = Arc::new(st.uploads.clone());
    router.get("/files/*path", move |req: Request| {
        let uploads = uploads.clone();
        async move { uploads.serve(req).await }
    });
    router
}
