# Database ORM

Toxi provides a database ORM (Object-Relational Mapping) system that makes it easy to work with databases in Rust applications.

## Overview

The database module provides:

- Multi-database support (PostgreSQL, MySQL, SQLite), with `?` placeholders rewritten per backend
- Connection pooling
- Model derive macro
- Migrations
- Soft deletes and timestamps
- Validation
- Relationships (`has_many`, `has_one`, `belongs_to`)

## Installation

`database` is in the default feature set. A model derives sqlx's `FromRow`
next to `Model`, so `sqlx` is a direct dependency too:

```toml
[dependencies]
toxi = { version = "4", features = ["database"] }
sqlx = { version = "0.8", default-features = false, features = ["derive"] }
```

## Database Connection

### Connecting to a Database

```rust,no_run
use toxi::db::DbPool;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Connect to PostgreSQL
    let db = DbPool::connect("postgresql://username:password@localhost/database").await?;

    // Connect to MySQL
    let db = DbPool::connect("mysql://username:password@localhost/database").await?;

    // Connect to SQLite
    let db = DbPool::connect("sqlite:my_database.db").await?;

    Ok(())
}
```

Read the URL from the environment (`DATABASE_URL`) rather than writing
credentials into the code.

### Connection Pool Options

```rust,no_run
use std::time::Duration;
use toxi::db::{DbPool, PoolOptions};

async fn connect() -> toxi::db::Result<DbPool> {
    let options = PoolOptions {
        max_connections: 20, // the total for this pool
        min_connections: 2,
        connect_timeout: Duration::from_secs(30),
        idle_timeout: Some(Duration::from_secs(600)),
        ..PoolOptions::default()
    };

    DbPool::connect_with_options("sqlite:my_database.db", options).await
}
```

`max_connections` is the total the pool will ever open against the server
(the default is 10). `PoolOptions::default().with_retries(3, delay)` retries a
failed first connection.

## Model Definition

Define database models using the `#[derive(Model)]` macro together with
sqlx's `#[derive(FromRow)]`, which reads a row into the struct:

```rust
use toxi::prelude::*;
use sqlx::FromRow;

#[derive(Model, FromRow, Serialize, Deserialize, Clone)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub created_at: i64,
    pub updated_at: i64,
}
```

The model needs an `id` field (`i64`, `Uuid` or `String`, or name another one
with `#[model(primary_key = "...")]`). Without `#[model(table = "...")]` the
table is the struct name lowercased plus `s`. The derive adds a `columns`
module next to the struct, so keep each model in its own module.

### Model Attributes

#### Timestamp Fields

Models can include automatic timestamp fields:

```rust
use toxi::prelude::*;
use sqlx::FromRow;

#[derive(Model, FromRow, Serialize, Deserialize, Clone)]
#[model(table = "posts")]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub content: String,
    pub created_at: i64,  // Will be set automatically on creation
    pub updated_at: i64,  // Will be set automatically on updates
}
```

An `i64` timestamp holds Unix seconds; `chrono::DateTime<Utc>` works too.

#### Soft Deletes

To enable soft deletes, include a `deleted_at` field:

```rust
use toxi::prelude::*;
use sqlx::FromRow;

#[derive(Model, FromRow, Serialize, Deserialize, Clone)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,  // Enables soft deletes
}
```

With soft deletes enabled, the `delete()` method will set the `deleted_at` field instead of removing the record from the database. The `find()` and `all()` methods, and `User::query()`, will automatically exclude soft-deleted records (`User::query().with_deleted()` includes them). `restore()` clears `deleted_at` again.

#### Field Validation

Models support validation rules via the `#[validate(...)]` attribute. Toxi will automatically generate a `validate(&self, db)` method for you.

```rust
use toxi::prelude::*;
use sqlx::FromRow;

#[derive(Model, FromRow, Serialize, Deserialize, Clone)]
#[model(table = "users")]
pub struct User {
    pub id: i64,

    // String length validation
    #[validate(length(min = 3, max = 50))]
    pub name: String,

    // Email format and database uniqueness validation
    #[validate(email, unique(table = "users", column = "email"))]
    pub email: String,

    // Numeric range validation
    #[validate(range(min = 18, max = 120))]
    pub age: i64,

    // URL format validation
    #[validate(url)]
    pub website: String,

    // Regex and custom function validation
    #[validate(regex = "^[a-zA-Z0-9]+$", custom = "check_username_blacklist")]
    pub username: String,

    pub created_at: i64,
    pub updated_at: i64,
}

impl User {
    // Custom validation logic
    async fn check_username_blacklist(&self, _db: &impl Database) -> std::result::Result<(), String> {
        if self.username == "admin" || self.username == "root" {
            Err("This username is reserved".to_string())
        } else {
            Ok(())
        }
    }
}
```

To run these validations, use `save_checked` (or `save`) rather than
`create` or `update`, which do not validate:

```rust,no_run
use toxi::prelude::*;
use sqlx::FromRow;

#[derive(Model, FromRow)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    #[validate(email)]
    pub email: String,
}

async fn register(db: &DbPool) -> std::result::Result<(), String> {
    let mut user = User { id: 0, email: "not-an-email".to_string() };

    // Returns OrmError::Validation("...") if rules fail
    match user.save_checked(db).await {
        Ok(()) => Ok(()),
        Err(OrmError::Validation(msg)) => Err(msg),
        Err(other) => Err(other.to_string()),
    }
}
```

## Model Operations

The examples in this section use this model:

```rust
use toxi::prelude::*;
use sqlx::FromRow;

#[derive(Model, FromRow, Serialize, Deserialize, Clone)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub created_at: i64,
    pub updated_at: i64,
}
```

### Create

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)] #[model(table = "users")]
# pub struct User { pub id: i64, pub name: String, pub email: String, pub created_at: i64, pub updated_at: i64 }
async fn create_user(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    let mut user = User {
        id: 0,
        name: "John Doe".to_string(),
        email: "john@example.com".to_string(),
        created_at: 0,  // Will be set automatically
        updated_at: 0,  // Will be set automatically
    };

    // Create the user in the database
    user.create(db).await?;

    // `create` does not read the generated id back, so `user.id` is still 0;
    // look the row up again if you need it
    println!("Created user {}", user.email);
    Ok(())
}
```

### Read

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)] #[model(table = "users")]
# pub struct User { pub id: i64, pub name: String, pub email: String, pub created_at: i64, pub updated_at: i64 }
// Find by ID
async fn find_user(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(user) = User::find(db, 1).await? {
        println!("Found user: {}", user.name);
    } else {
        println!("User not found");
    }
    Ok(())
}

// Find all users
async fn find_all_users(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    let users = User::all(db).await?;
    println!("Found {} users", users.len());
    Ok(())
}

// Filtered, with bound values
async fn find_by_email(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    let users = User::query()
        .filter_eq("email", "john@example.com")
        .order_by("id", SortDirection::Asc)
        .fetch_all(db)
        .await?;
    println!("Found {} users", users.len());
    Ok(())
}
```

### Update

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)] #[model(table = "users")]
# pub struct User { pub id: i64, pub name: String, pub email: String, pub created_at: i64, pub updated_at: i64 }
async fn update_user(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    let mut user = User::find_or_fail(db, 1).await?;
    user.name = "Jane Doe".to_string();

    // Update the user in the database
    user.update(db).await?;

    println!("Updated user: {}", user.name);
    Ok(())
}
```

### Delete

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)] #[model(table = "users")]
# pub struct User { pub id: i64, pub name: String, pub email: String, pub created_at: i64, pub updated_at: i64 }
// Soft delete (if enabled) or hard delete
async fn delete_user(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    let user = User::find_or_fail(db, 1).await?;
    user.delete(db).await?;

    println!("User deleted");
    Ok(())
}

// Hard delete regardless of soft delete setting
async fn force_delete_user(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    let user = User::find_or_fail(db, 1).await?;
    user.force_delete(db).await?;

    println!("User permanently deleted");
    Ok(())
}
```

### Save (Create or Update)

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)] #[model(table = "users")]
# pub struct User { pub id: i64, pub name: String, pub email: String, pub created_at: i64, pub updated_at: i64 }
async fn save_user(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    let mut user = User::find(db, 1).await?.unwrap_or_else(|| User {
        id: 0,
        name: "New User".to_string(),
        email: "new@example.com".to_string(),
        created_at: 0,
        updated_at: 0,
    });

    user.name = "Updated Name".to_string();

    // create when id is 0, update otherwise; runs validate() first
    user.save(db).await?;

    Ok(())
}
```

## Relationships

Toxi provides an ActiveRecord-style syntax for defining relationships between models.
Using the `has_many`, `has_one`, and `belongs_to` attributes, the framework will automatically generate asynchronous lazy-loading accessor methods for your models, plus `eager_load_<name>` functions that load the relation for many parents in one query.

```rust
mod user {
    use toxi::prelude::*;
    use sqlx::FromRow;
    use crate::{post::Post, profile::Profile};

    #[derive(Model, FromRow, Clone, Serialize, Deserialize)]
    #[model(table = "users")]
    #[has_many(model = "Post", foreign_key = "user_id", name = "posts")]
    #[has_one(model = "Profile", foreign_key = "user_id", name = "profile")]
    pub struct User {
        pub id: i64,
        pub name: String,
    }
}

mod post {
    use toxi::prelude::*;
    use sqlx::FromRow;
    use crate::user::User;

    #[derive(Model, FromRow, Clone, Serialize, Deserialize)]
    #[model(table = "posts")]
    #[belongs_to(model = "User", foreign_key = "user_id", name = "user")]
    pub struct Post {
        pub id: i64,
        pub user_id: i64,
        pub title: String,
    }
}

mod profile {
    use toxi::prelude::*;
    use sqlx::FromRow;

    #[derive(Model, FromRow, Clone, Serialize, Deserialize)]
    #[model(table = "profiles")]
    pub struct Profile {
        pub id: i64,
        pub user_id: i64,
        pub bio: String,
    }
}
# fn main() {}
```

Each model sits in its own module because the derive adds a `columns`
module beside every model. Relations key on `i64` ids.

### Accessing Relationships

Once defined, you can fetch related models asynchronously by passing a database reference:

```rust,no_run
# mod user { use toxi::prelude::*; use crate::{post::Post, profile::Profile};
#   #[derive(Model, sqlx::FromRow, Clone)] #[model(table = "users")]
#   #[has_many(model = "Post", foreign_key = "user_id", name = "posts")]
#   #[has_one(model = "Profile", foreign_key = "user_id", name = "profile")]
#   pub struct User { pub id: i64, pub name: String } }
# mod post { use toxi::prelude::*; use crate::user::User;
#   #[derive(Model, sqlx::FromRow, Clone)] #[model(table = "posts")]
#   #[belongs_to(model = "User", foreign_key = "user_id", name = "user")]
#   pub struct Post { pub id: i64, pub user_id: i64, pub title: String } }
# mod profile { use toxi::prelude::*;
#   #[derive(Model, sqlx::FromRow, Clone)] #[model(table = "profiles")]
#   pub struct Profile { pub id: i64, pub user_id: i64, pub bio: String } }
# use toxi::prelude::*;
# use user::User; use post::Post;
# fn main() {}
async fn fetch_user_data(db: &DbPool) -> Result<(), Box<dyn std::error::Error>> {
    let user = User::find_or_fail(db, 1).await?;

    // Fetch all posts belonging to the user (Has Many)
    let posts: Vec<Post> = user.posts(db).await?;
    println!("User has {} posts", posts.len());

    // Fetch the user's profile (Has One)
    if let Some(profile) = user.profile(db).await? {
        println!("Profile Bio: {}", profile.bio);
    }

    // Fetch the post's author (Belongs To)
    if let Some(post) = posts.first() {
        if let Some(author) = post.user(db).await? {
            println!("Author name: {}", author.name);
        }
    }

    Ok(())
}
```

## Raw Queries

For more complex operations, you can execute raw SQL. Build statements with
`toxi::db::query`, which binds values and rewrites `?` placeholders for the
backend you are connected to:

```rust,no_run
use toxi::prelude::*;

async fn custom_query(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    // Execute a query that doesn't return results
    let rows_affected = db
        .execute_sql(toxi::db::query("UPDATE users SET name = ? WHERE email IS NULL").bind("Anonymous"))
        .await?;
    println!("Updated {} rows", rows_affected);

    // Query multiple rows
    let rows = db
        .fetch_all_sql(toxi::db::query("SELECT id, name, email FROM users WHERE active = ?").bind(1_i64))
        .await?;
    for row in rows {
        let id: i64 = row.try_get("id")?;
        let name: String = row.try_get("name")?;
        let email: String = row.try_get("email")?;

        println!("User {}: {} ({})", id, name, email);
    }

    Ok(())
}
```

`db.execute(sql)` and `db.query(sql)` take a plain string with nothing bound;
keep them for fixed SQL such as DDL, never for user input.

## Transactions

Toxi supports database transactions. A `DbTransaction` implements `Database`,
so models and queries run on it the same way:

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)] #[model(table = "users")]
# pub struct User { pub id: i64, pub name: String, pub email: String, pub created_at: i64, pub updated_at: i64 }
async fn transaction_example(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    let tx = db.begin_transaction().await?;

    // Perform operations within the transaction
    let mut user = User {
        id: 0,
        name: "Transaction User".to_string(),
        email: "transaction@example.com".to_string(),
        created_at: 0,
        updated_at: 0,
    };

    user.create(&tx).await?;

    // If everything succeeds, commit the transaction
    tx.commit().await?;

    println!("Transaction committed successfully");
    Ok(())
}

// Example with rollback on error
async fn transaction_with_rollback(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    let tx = db.begin_transaction().await?;

    // Perform operations
    let mut user = User {
        id: 0,
        name: "Test User".to_string(),
        email: "test@example.com".to_string(),
        created_at: 0,
        updated_at: 0,
    };

    user.create(&tx).await?;

    // Simulate an error condition
    if user.name == "Test User" {
        // Rollback the transaction
        tx.rollback().await?;
        println!("Transaction rolled back");
        return Ok(());
    }

    // If no error, commit
    tx.commit().await?;
    println!("Transaction committed");
    Ok(())
}
```

`DbPool::with_transaction(|tx| async move { ... })` commits on `Ok` and rolls
back on `Err` for you.

## Migrations

Toxi provides a migration system to manage database schema changes. Migrations
are SQL files in a directory (the CLI runs them with `toxi migrate`):

```rust,no_run
use toxi::prelude::*;
use toxi::db::MigrationManager;

// Run all pending migrations
async fn run_migrations(db: &impl Database) -> Result<(), Box<dyn std::error::Error>> {
    let applied = MigrationManager::new("migrations")
        .apply_pending_migrations(db)
        .await?;
    println!("applied {} migrations", applied.len());
    Ok(())
}
```

## Complete Example

Here's a complete example showing how to use the database functionality:

```rust,no_run
use toxi::prelude::*;
use sqlx::FromRow;
use std::sync::Arc;

#[derive(Model, FromRow, Serialize, Deserialize, Clone)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,  // Enable soft deletes
}

#[derive(Deserialize)]
struct NewUser {
    name: String,
    email: String,
}

struct AppState {
    db: DbPool,
}

fn db_error(e: impl std::fmt::Display) -> Error {
    Error::InternalServerError(e.to_string())
}

async fn create_user_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<NewUser>,
) -> Result<Response> {
    let mut user = User {
        id: 0,
        name: payload.name,
        email: payload.email,
        created_at: 0,
        updated_at: 0,
        deleted_at: None,
    };

    user.create(&state.db).await.map_err(db_error)?;

    Ok(Response::json(&user).with_status(StatusCode::CREATED))
}

async fn get_user_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> Result<Response> {
    match User::find(&state.db, id).await {
        Ok(Some(user)) => Ok(Response::json(&user)),
        Ok(None) => Err(Error::NotFound(format!("user {id}"))),
        Err(e) => Err(db_error(e)),
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let db = DbPool::connect("sqlite::memory:").await.map_err(db_error)?;
    db.execute(
        "CREATE TABLE users (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL,
         email TEXT NOT NULL, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
         deleted_at INTEGER)",
    )
    .await
    .map_err(db_error)?;

    let state = Arc::new(AppState { db });

    let mut router = Router::new();
    router.with_state(state);
    router.post("/users", create_user_handler);
    router.get("/users/:id", get_user_handler);

    Server::new(router).listen("127.0.0.1:3000").await
}
```

## Best Practices

1. **Always use connection pooling** in production applications
2. **Validate input data** before saving to the database (`save_checked`)
3. **Use transactions** for operations that need to be atomic
4. **Handle errors appropriately** and provide meaningful error messages
5. **Use migrations** to manage database schema changes
6. **Consider using soft deletes** for data that might need to be recovered
7. **Index frequently queried columns** for better performance
