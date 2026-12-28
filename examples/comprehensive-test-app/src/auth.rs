use toxi::prelude::*;
use toxi_auth::JwtManager;
use std::sync::Arc;

pub async fn init_auth() -> Result<Arc<JwtManager>> {
    println!("Initializing auth...");

    // In a real app, this would come from config
    let secret = "my_secret_key".to_string();

    let auth = JwtManager::new(secret);

    println!("Auth initialized.");
    Ok(Arc::new(auth))
}

async fn login(_req: Request) -> Result<Response> {
    Ok(Response::json(serde_json::json!({ "token": "dummy_token" })))
}

async fn register(_req: Request) -> Result<Response> {
    Ok(Response::json(serde_json::json!({ "status": "registered" })))
}

pub fn auth_routes(router: &mut Router) {
    router.post("/auth/login", login);
    router.post("/auth/register", register);
}
