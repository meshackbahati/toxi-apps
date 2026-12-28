use toxi::prelude::*;
use toxi_macros::Model;
use serde::{Deserialize, Serialize};

// Define a simple model
#[derive(Debug, Clone, Serialize, Deserialize, Model)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub created_at: i64,
    pub updated_at: i64,
}

// Model needs a FromRow alongside it. toxi re-exports sqlx, so there is
// nothing extra in Cargo.toml.
impl<'r> toxi::db::sqlx::FromRow<'r, toxi::db::sqlx::any::AnyRow> for User {
    fn from_row(row: &'r toxi::db::sqlx::any::AnyRow) -> toxi::db::sqlx::Result<Self> {
        use toxi::db::sqlx::Row;
        Ok(Self {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            email: row.try_get("email")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    println!("=== Toxi Single File Example ===\n");

    // Load configuration from toxi.toml, falling back to the defaults
    let config = Config::load().unwrap_or_default();

    println!(
        "Server would run on: {}:{}",
        config.server.host, config.server.port
    );
    println!("Database URL: {}", config.database.url);
    println!();

    // Example: Create a simple HTTP server
    println!("Starting HTTP server...");

    let mut app = Router::new();
    app.get("/", get_root);
    app.get("/health", get_health);
    app.get("/users", get_users);

    println!("Routes registered:");
    println!("  GET /         -> Root handler");
    println!("  GET /health   -> Health check");
    println!("  GET /users    -> List users\n");

    // Note: In standalone mode, we just demonstrate the setup
    // To actually start the server, uncomment the line below:
    // Server::new(app).listen(([127, 0, 0, 1], 3000)).await?;

    println!("Server setup complete (not binding in demo mode)");
    println!("\n=== Example completed successfully ===");

    Ok(())
}

// Route handlers
async fn get_root(_req: Request) -> Result<Response> {
    Ok(Response::json(serde_json::json!({
        "message": "Welcome to Toxi!",
        "version": "4.0.0"
    })))
}

async fn get_health(_req: Request) -> Result<Response> {
    Ok(Response::json(serde_json::json!({
        "status": "healthy",
        "timestamp": chrono::Utc::now().timestamp()
    })))
}

async fn get_users(_req: Request) -> Result<Response> {
    // In a real app, you would fetch from database:
    // let users = User::query().fetch_all(&db).await?;

    let users = vec![
        serde_json::json!({ "id": 1, "name": "Alice", "email": "alice@example.com" }),
        serde_json::json!({ "id": 2, "name": "Bob", "email": "bob@example.com" }),
    ];

    Ok(Response::json(&users))
}
