mod db;
mod auth;
mod queue;
mod realtime;

use toxi::prelude::*;

async fn health(_req: Request) -> Result<Response> {
    Ok(Response::json(serde_json::json!({ "status": "ok" })))
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt::init();
    
    println!("Starting Comprehensive Test App...");
    
    // Initialize components
    let _db = db::init_db().await?;
    let _auth = auth::init_auth().await?;
    let _queue = queue::init_queue().await?;
    let _realtime = realtime::init_realtime().await?;
    
    // Create router
    let mut router = Router::new();
    
    // Register routes
    auth::auth_routes(&mut router);
    queue::queue_routes(&mut router);
    realtime::realtime_routes(&mut router);
    
    // Basic health check
    router.get("/health", health);

    // Start server
    println!("Listening on http://127.0.0.1:3000");

    Server::new(router).listen("127.0.0.1:3000").await
}
