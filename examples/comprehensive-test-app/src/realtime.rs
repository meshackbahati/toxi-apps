use toxi::prelude::*;
use toxi_realtime::WebSocketManager;
use std::sync::Arc;

pub async fn init_realtime() -> Result<Arc<WebSocketManager>> {
    println!("Initializing realtime...");

    let realtime = WebSocketManager::new();

    println!("Realtime initialized.");
    Ok(Arc::new(realtime))
}

// The upgrade itself lives in the realtime guide; this is only a placeholder route.
async fn ws(_req: Request) -> Result<Response> {
    Ok(Response::text("WebSocket endpoint"))
}

pub fn realtime_routes(router: &mut Router) {
    router.get("/ws", ws);
}
