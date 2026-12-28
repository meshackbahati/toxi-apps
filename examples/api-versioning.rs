// Example: API Versioning in Toxi
// Demonstrates URL-based, header-based, and query parameter-based versioning

use toxi::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

#[derive(Debug, Serialize, Deserialize, Clone)]
struct UserV1 {
    id: u64,
    name: String,
    email: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct UserV2 {
    id: u64,
    name: String,
    email: String,
    created_at: String,
    updated_at: String,
    profile: UserProfile,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct UserProfile {
    bio: Option<String>,
    avatar_url: Option<String>,
    is_verified: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct ApiResponse<T> {
    version: String,
    data: T,
    timestamp: String,
}

#[derive(Clone)]
struct UserStore {
    users: Arc<RwLock<HashMap<u64, UserV1>>>,
    next_id: Arc<RwLock<u64>>,
}

impl UserStore {
    fn new() -> Self {
        let mut users = HashMap::new();
        users.insert(1, UserV1 {
            id: 1,
            name: "Alice Johnson".to_string(),
            email: "alice@example.com".to_string(),
        });
        users.insert(2, UserV1 {
            id: 2,
            name: "Bob Smith".to_string(),
            email: "bob@example.com".to_string(),
        });
        
        Self {
            users: Arc::new(RwLock::new(users)),
            next_id: Arc::new(RwLock::new(3)),
        }
    }
    
    fn get_user(&self, id: u64) -> Option<UserV1> {
        let users = self.users.read().unwrap();
        users.get(&id).cloned()
    }
    
    fn get_all_users(&self) -> Vec<UserV1> {
        let users = self.users.read().unwrap();
        users.values().cloned().collect()
    }
    
    fn create_user(&self, mut user: UserV1) -> Result<UserV1> {
        let mut next_id = self.next_id.write().unwrap();
        let id = *next_id;
        user.id = id;
        *next_id += 1;
        
        drop(next_id);
        
        let mut users = self.users.write().unwrap();
        users.insert(id, user.clone());
        Ok(user)
    }
}

#[derive(Clone)]
struct AppState {
    user_store: UserStore,
}

#[derive(Deserialize)]
struct CreateUserRequest {
    name: String,
    email: String,
}

// Version 1 API handlers
async fn v1_get_user(
    State(state): State<Arc<AppState>>,
    Path(params): Path<serde_json::Value>
) -> Result<Response> {
    let id = params["id"].as_u64().ok_or_else(|| 
        Error::BadRequest("Invalid user ID format".to_string())
    )?;
    
    match state.user_store.get_user(id) {
        Some(user) => {
            let response = ApiResponse {
                version: "v1".to_string(),
                data: user,
                timestamp: chrono::Utc::now().to_rfc3339(),
            };
            Ok(Response::json(serde_json::json!(response)))
        },
        None => Err(Error::NotFound("user not found".to_string())),
    }
}

async fn v1_list_users(
    State(state): State<Arc<AppState>>
) -> Result<Response> {
    let users = state.user_store.get_all_users();
    let response = ApiResponse {
        version: "v1".to_string(),
        data: users,
        timestamp: chrono::Utc::now().to_rfc3339(),
    };
    Ok(Response::json(serde_json::json!(response)))
}

async fn v1_create_user(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateUserRequest>
) -> Result<Response> {
    let user = UserV1 {
        id: 0, // Will be assigned by store
        name: payload.name,
        email: payload.email,
    };
    
    let created_user = state.user_store.create_user(user)?;
    let response = ApiResponse {
        version: "v1".to_string(),
        data: created_user,
        timestamp: chrono::Utc::now().to_rfc3339(),
    };
    
    let mut response = Response::json(serde_json::json!(response));
    *response.status_mut() = StatusCode::CREATED;
    Ok(response)
}

// Version 2 API handlers
async fn v2_get_user(
    State(state): State<Arc<AppState>>,
    Path(params): Path<serde_json::Value>
) -> Result<Response> {
    let id = params["id"].as_u64().ok_or_else(|| 
        Error::BadRequest("Invalid user ID format".to_string())
    )?;
    
    match state.user_store.get_user(id) {
        Some(v1_user) => {
            // Transform V1 user to V2 user
            let v2_user = UserV2 {
                id: v1_user.id,
                name: v1_user.name,
                email: v1_user.email,
                created_at: chrono::Utc::now().to_rfc3339(),
                updated_at: chrono::Utc::now().to_rfc3339(),
                profile: UserProfile {
                    bio: Some("Default bio".to_string()),
                    avatar_url: None,
                    is_verified: false,
                },
            };
            
            let response = ApiResponse {
                version: "v2".to_string(),
                data: v2_user,
                timestamp: chrono::Utc::now().to_rfc3339(),
            };
            Ok(Response::json(serde_json::json!(response)))
        },
        None => Err(Error::NotFound("user not found".to_string())),
    }
}

async fn v2_list_users(
    State(state): State<Arc<AppState>>
) -> Result<Response> {
    let v1_users = state.user_store.get_all_users();
    
    // Transform V1 users to V2 users
    let v2_users: Vec<UserV2> = v1_users.into_iter().map(|v1_user| UserV2 {
        id: v1_user.id,
        name: v1_user.name,
        email: v1_user.email,
        created_at: chrono::Utc::now().to_rfc3339(),
        updated_at: chrono::Utc::now().to_rfc3339(),
        profile: UserProfile {
            bio: Some("Default bio".to_string()),
            avatar_url: None,
            is_verified: false,
        },
    }).collect();
    
    let response = ApiResponse {
        version: "v2".to_string(),
        data: v2_users,
        timestamp: chrono::Utc::now().to_rfc3339(),
    };
    Ok(Response::json(serde_json::json!(response)))
}

async fn v2_create_user(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateUserRequest>
) -> Result<Response> {
    let v1_user = UserV1 {
        id: 0, // Will be assigned by store
        name: payload.name,
        email: payload.email,
    };
    
    let created_v1_user = state.user_store.create_user(v1_user)?;
    
    // Transform to V2 user
    let v2_user = UserV2 {
        id: created_v1_user.id,
        name: created_v1_user.name,
        email: created_v1_user.email,
        created_at: chrono::Utc::now().to_rfc3339(),
        updated_at: chrono::Utc::now().to_rfc3339(),
        profile: UserProfile {
            bio: Some("Default bio".to_string()),
            avatar_url: None,
            is_verified: false,
        },
    };
    
    let response = ApiResponse {
        version: "v2".to_string(),
        data: v2_user,
        timestamp: chrono::Utc::now().to_rfc3339(),
    };
    
    let mut response = Response::json(serde_json::json!(response));
    *response.status_mut() = StatusCode::CREATED;
    Ok(response)
}


// Requested version, read off the Accept header
// (application/vnd.api+json;version=2) or the x-api-version header.
// A handler that takes other extractors cannot also take the raw Request,
// so anything it needs off the wire comes through an extractor like this.
struct ApiVersion(u64);

impl FromRequest for ApiVersion {
    async fn from_request(req: &mut Request) -> Result<Self> {
        let headers = req.headers();
        if let Some(accept) = headers.get("accept").and_then(|hv| hv.to_str().ok()) {
            if accept.contains("version=2") {
                return Ok(ApiVersion(2));
            }
        }
        let explicit = headers
            .get("x-api-version")
            .and_then(|hv| hv.to_str().ok())
            .and_then(|s| s.parse().ok());
        Ok(ApiVersion(explicit.unwrap_or(1)))
    }
}

// Version-agnostic handler that determines version from headers
async fn versioned_api_handler(
    State(state): State<Arc<AppState>>,
    ApiVersion(version): ApiVersion,
) -> Result<Response> {
    
    match version {
        1 => {
            let users = state.user_store.get_all_users();
            let response = ApiResponse {
                version: "v1".to_string(),
                data: users,
                timestamp: chrono::Utc::now().to_rfc3339(),
            };
            Ok(Response::json(serde_json::json!(response)))
        },
        2 => {
            let v1_users = state.user_store.get_all_users();
            let v2_users: Vec<UserV2> = v1_users.into_iter().map(|v1_user| UserV2 {
                id: v1_user.id,
                name: v1_user.name,
                email: v1_user.email,
                created_at: chrono::Utc::now().to_rfc3339(),
                updated_at: chrono::Utc::now().to_rfc3339(),
                profile: UserProfile {
                    bio: Some("Default bio".to_string()),
                    avatar_url: None,
                    is_verified: false,
                },
            }).collect();
            
            let response = ApiResponse {
                version: "v2".to_string(),
                data: v2_users,
                timestamp: chrono::Utc::now().to_rfc3339(),
            };
            Ok(Response::json(serde_json::json!(response)))
        },
        _ => Err(Error::BadRequest("Unsupported API version".to_string())),
    }
}

// Version-agnostic handler that determines version from query parameter
async fn query_versioned_handler(
    State(state): State<Arc<AppState>>,
    Query(params): Query<serde_json::Value>,
    ApiVersion(header_version): ApiVersion,
) -> Result<Response> {
    // Query parameter wins, the headers are the fallback
    let version = params["version"].as_u64().unwrap_or(header_version);
    
    match version {
        1 => {
            let users = state.user_store.get_all_users();
            let response = ApiResponse {
                version: "v1".to_string(),
                data: users,
                timestamp: chrono::Utc::now().to_rfc3339(),
            };
            Ok(Response::json(serde_json::json!(response)))
        },
        2 => {
            let v1_users = state.user_store.get_all_users();
            let v2_users: Vec<UserV2> = v1_users.into_iter().map(|v1_user| UserV2 {
                id: v1_user.id,
                name: v1_user.name,
                email: v1_user.email,
                created_at: chrono::Utc::now().to_rfc3339(),
                updated_at: chrono::Utc::now().to_rfc3339(),
                profile: UserProfile {
                    bio: Some("Default bio".to_string()),
                    avatar_url: None,
                    is_verified: false,
                },
            }).collect();
            
            let response = ApiResponse {
                version: "v2".to_string(),
                data: v2_users,
                timestamp: chrono::Utc::now().to_rfc3339(),
            };
            Ok(Response::json(serde_json::json!(response)))
        },
        _ => Err(Error::BadRequest(format!("Unsupported API version: {}", version))),
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    println!("🚀 Starting Toxi API Versioning Demo");
    println!("📍 Listening on http://127.0.0.1:3000");
    println!("📋 API Versioning Approaches Demonstrated:");
    println!("   • URL-based versioning (e.g., /api/v1/users, /api/v2/users)");
    println!("   • Header-based versioning (Accept: application/vnd.api+json;version=2)");
    println!("   • Query parameter versioning (e.g., ?version=2)");
    println!();
    println!("🧪 Test endpoints:");
    println!("   GET  http://localhost:3000/api/v1/users");
    println!("   GET  http://localhost:3000/api/v2/users");
    println!("   GET  http://localhost:3000/versioned (try with header: Accept: application/vnd.api+json;version=2)");
    println!("   GET  http://localhost:3000/query-versioned?version=2");
    println!();

    let user_store = UserStore::new();
    let app_state = Arc::new(AppState {
        user_store,
    });

    let mut router = Router::new();
    
    // URL-based versioning
    router.get("/api/v1/users", v1_list_users);
    router.get("/api/v1/users/:id", v1_get_user);
    router.post("/api/v1/users", v1_create_user);
    
    router.get("/api/v2/users", v2_list_users);
    router.get("/api/v2/users/:id", v2_get_user);
    router.post("/api/v2/users", v2_create_user);
    
    // Header-based versioning
    router.get("/versioned", versioned_api_handler);
    
    // Query parameter versioning
    router.get("/query-versioned", query_versioned_handler);

    router.with_state(app_state);

    Server::new(router)
        .listen("127.0.0.1:3000")
        .await?;

    Ok(())
}