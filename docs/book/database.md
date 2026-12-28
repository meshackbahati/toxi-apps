# Database ORM

Toxi provides a powerful Object-Relational Mapping (ORM) system that allows you to work with databases using Rust structs. This chapter covers how to define models, perform database operations, and use relationships.

## Overview

The Toxi ORM provides:
- Type-safe database operations
- Model definitions with derive macros
- Relationship management
- Migrations and schema management
- Query building capabilities
- Validation and hooks

## Model Definition

Define your database models using the `Model` derive macro:

```rust
use toxi::prelude::*;

#[derive(Model, sqlx::FromRow, Serialize, Deserialize)]
#[model(table = "users")]
pub struct User {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub created_at: i64,
    pub updated_at: i64,
}
```

`Model` writes the ORM methods and sqlx's `FromRow` reads a row into the
struct; both are needed, so `sqlx` goes in your `Cargo.toml` as well.
`created_at` and `updated_at` are filled in on write.

## Basic CRUD Operations

### Creating Records

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)]
# #[model(table = "users")]
# pub struct User { pub id: i64, pub email: String, pub name: String, pub created_at: i64, pub updated_at: i64 }
async fn create_user(db: &DbPool) -> AnyResult<()> {
    let mut user = User {
        id: 0,
        email: "john@example.com".to_string(),
        name: "John Doe".to_string(),
        created_at: 0,
        updated_at: 0,
    };

    // id 0 means "not saved yet", so save() inserts; it validates first
    user.save(db).await?;
    // the generated id is not read back into `user`
    println!("Created user {}", user.email);

    Ok(())
}
```

### Reading Records

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)]
# #[model(table = "users")]
# pub struct User { pub id: i64, pub email: String, pub name: String, pub created_at: i64, pub updated_at: i64 }
async fn find_users(db: &DbPool) -> AnyResult<()> {
    // Find all users
    let all_users = User::all(db).await?;
    println!("Found {} users", all_users.len());

    // Find user by ID
    if let Some(user) = User::find(db, 1).await? {
        println!("Found user: {}", user.name);
    }

    // Find users with conditions
    let johns = User::query()
        .filter_like("name", "John%")
        .fetch_all(db)
        .await?;
    println!("{} Johns", johns.len());

    Ok(())
}
```

### Updating Records

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)]
# #[model(table = "users")]
# pub struct User { pub id: i64, pub email: String, pub name: String, pub created_at: i64, pub updated_at: i64 }
async fn update_user(db: &DbPool) -> AnyResult<()> {
    if let Some(mut user) = User::find(db, 1).await? {
        user.name = "John Updated".to_string();
        user.save(db).await?; // id > 0, so this is an UPDATE
    }
    Ok(())
}
```

### Deleting Records

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)]
# #[model(table = "users")]
# pub struct User { pub id: i64, pub email: String, pub name: String, pub created_at: i64, pub updated_at: i64 }
async fn delete_user(db: &DbPool) -> AnyResult<()> {
    if let Some(user) = User::find(db, 1).await? {
        user.delete(db).await?;
    }
    Ok(())
}
```

## Relationships

Define relationships between models with `has_many`, `has_one` and
`belongs_to` on the struct. Each generates an accessor that runs the query,
and an `eager_load_<name>` that loads the relation for many parents at once.
Put each model in its own module, because the derive adds a `columns` module
beside it:

```rust,no_run
mod user {
    use toxi::prelude::*;
    use super::{comment::Comment, post::Post};

    #[derive(Model, sqlx::FromRow, Serialize, Deserialize, Clone)]
    #[model(table = "users")]
    #[has_many(model = "Post", foreign_key = "user_id", name = "posts")]
    #[has_many(model = "Comment", foreign_key = "user_id", name = "comments")]
    pub struct User {
        pub id: i64,
        pub email: String,
        pub name: String,
        pub created_at: i64,
        pub updated_at: i64,
    }
}

mod post {
    use toxi::prelude::*;
    use super::user::User;

    #[derive(Model, sqlx::FromRow, Serialize, Deserialize, Clone)]
    #[model(table = "posts")]
    #[belongs_to(model = "User", foreign_key = "user_id", name = "author")]
    pub struct Post {
        pub id: i64,
        pub title: String,
        pub content: String,
        pub user_id: i64,  // Foreign key
        pub created_at: i64,
    }
}

mod comment {
    use toxi::prelude::*;

    #[derive(Model, sqlx::FromRow, Serialize, Deserialize, Clone)]
    #[model(table = "comments")]
    pub struct Comment {
        pub id: i64,
        pub content: String,
        pub user_id: i64,  // Foreign key
        pub post_id: i64,  // Foreign key
        pub created_at: i64,
    }
}

use toxi::prelude::*;
use user::User;

// Access related records
async fn work_with_relationships(db: &DbPool) -> AnyResult<()> {
    // Find a user
    if let Some(user) = User::find(db, 1).await? {
        // Find user's posts
        let posts = user.posts(db).await?;
        println!("User {} has {} posts", user.name, posts.len());

        // Find user's comments
        let comments = user.comments(db).await?;
        println!("User {} has {} comments", user.name, comments.len());

        // and back again
        if let Some(post) = posts.first() {
            let author = post.author(db).await?;
            println!("written by {:?}", author.map(|a| a.name));
        }
    }

    Ok(())
}
# fn main() { let _ = work_with_relationships; }
```

Relations key on `i64` ids.

## Query Building

Use the query builder for complex queries. Values are bound, never pasted
into the SQL:

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)]
# #[model(table = "users")]
# pub struct User { pub id: i64, pub email: String, pub name: String, pub created_at: i64, pub updated_at: i64 }
async fn complex_queries(db: &DbPool) -> AnyResult<()> {
    // Find users with custom conditions
    let users = User::query()
        .filter_like("name", "%John%")
        .filter_gt("created_at", 0_i64)
        .fetch_all(db)
        .await?;
    println!("Found {} users matching criteria", users.len());

    // Find with ordering
    let recent_users = User::query()
        .order_by("created_at", SortDirection::Desc)
        .limit(10)
        .fetch_all(db)
        .await?;
    println!("{} recent", recent_users.len());

    // Joins and aggregates: raw SQL through toxi::db::query
    let rows = db
        .fetch_all_sql(toxi::db::query(
            "SELECT u.id, COUNT(p.id) AS post_count
             FROM users u
             LEFT JOIN posts p ON u.id = p.user_id
             GROUP BY u.id
             ORDER BY post_count DESC
             LIMIT ?",
        ).bind(10_i64))
        .await?;
    for row in rows {
        let id: i64 = row.try_get("id")?;
        let post_count: i64 = row.try_get("post_count")?;
        println!("user {id}: {post_count} posts");
    }

    Ok(())
}
```

## Migrations
 
Toxi uses SQL-based migrations managed by the `toxi-cli`. 
 
Create a migration:
```bash
toxi generate migration create_users_table
```

This creates a `.sql` file in `migrations/`:
```sql
-- migrate:up
CREATE TABLE users (
    id SERIAL PRIMARY KEY,
    email VARCHAR(255) UNIQUE NOT NULL,
    name VARCHAR(255) NOT NULL,
    created_at BIGINT DEFAULT 0,
    updated_at BIGINT DEFAULT 0
);

-- migrate:down
DROP TABLE users;
```

Run migrations:
```bash
toxi migrate run
```

## Validation

Add validation to your models with `#[validate(...)]` on fields: `email`,
`url`, `length(min, max)`, `range(min, max)`, `regex = "..."`,
`unique(table, column)` and `custom = "method"`. The derive turns them into a
`validate()` method, which `save` and `save_checked` run before writing
(`create` and `update` do not):

```rust,no_run
use toxi::prelude::*;

#[derive(Model, sqlx::FromRow, Serialize, Deserialize)]
#[model(table = "users")]
pub struct ValidatedUser {
    pub id: i64,
    #[validate(email, unique(table = "users", column = "email"))]
    pub email: String,
    #[validate(length(min = 1, max = 100))]
    pub name: String,
    #[validate(custom = "validate_age")]
    pub age: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl ValidatedUser {
    // Validation method, called by validate()
    async fn validate_age(&self, _db: &impl Database) -> Result<(), String> {
        if self.age < 13 {
            Err("User must be at least 13 years old".to_string())
        } else if self.age > 120 {
            Err("Invalid age".to_string())
        } else {
            Ok(())
        }
    }

    // work around a save, instead of a hook
    async fn save_normalised(&mut self, db: &DbPool) -> Result<(), String> {
        self.email = self.email.trim().to_lowercase();
        match self.save_checked(db).await {
            Ok(()) => {
                println!("User {} saved", self.name);
                Ok(())
            }
            Err(OrmError::Validation(msg)) => Err(msg),
            Err(e) => Err(e.to_string()),
        }
    }
}
```

The `Model` trait also has `before_save`, `after_save` and the other
lifecycle hooks, but `#[derive(Model)]` writes the whole impl with the
default (empty) hooks. To override one, implement `Model` by hand, or wrap
the call in your own method as above.

## Transactions

Perform operations within transactions. A `DbTransaction` implements
`Database`, so models run on it like on the pool:

```rust,no_run
mod user {
    use toxi::prelude::*;
    #[derive(Model, sqlx::FromRow)]
    #[model(table = "users")]
    pub struct User { pub id: i64, pub email: String, pub name: String, pub created_at: i64, pub updated_at: i64 }
}
mod post {
    use toxi::prelude::*;
    #[derive(Model, sqlx::FromRow)]
    #[model(table = "posts")]
    pub struct Post { pub id: i64, pub title: String, pub content: String, pub user_id: i64, pub created_at: i64 }
}
use toxi::prelude::*;
use post::Post;
use user::User;

async fn transaction_example(db: &DbPool) -> AnyResult<()> {
    // Start a transaction
    let tx = db.begin_transaction().await?;

    let result: AnyResult<i64> = async {
        // Create user
        let mut user = User {
            id: 0,
            email: "transaction@example.com".to_string(),
            name: "Transaction User".to_string(),
            created_at: 0,
            updated_at: 0,
        };
        user.create(&tx).await?;

        // create() does not read the id back, so fetch it inside the transaction
        let row = tx
            .fetch_one_sql(toxi::db::query("SELECT id FROM users WHERE email = ?").bind(&user.email))
            .await?
            .ok_or_else(|| Error::InternalServerError("user vanished".to_string()))?;
        let user_id: i64 = row.try_get("id")?;

        // Create a post for the user
        let mut post = Post {
            id: 0,
            title: "First Post".to_string(),
            content: "Hello, world!".to_string(),
            user_id,
            created_at: 0,
        };
        post.create(&tx).await?;

        Ok(user_id)
    }
    .await;

    match result {
        Ok(user_id) => {
            // Commit the transaction
            tx.commit().await?;
            println!("Successfully created user {} and associated post", user_id);
        }
        Err(e) => {
            // Rollback the transaction
            tx.rollback().await?;
            println!("Transaction failed: {}", e);
            return Err(e);
        }
    }

    Ok(())
}
# fn main() { let _ = transaction_example; }
```

`DbPool::with_transaction(|tx| async move { ... })` does the commit and
rollback for you.

## Soft Deletes

Models can support soft deletes. A `deleted_at` field of type `Option<i64>`
(or `Option<DateTime<Utc>>`) is all it takes:

```rust,no_run
use toxi::prelude::*;

#[derive(Model, sqlx::FromRow, Serialize, Deserialize)]
#[model(table = "soft_delete_users")]
pub struct SoftDeleteUser {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub deleted_at: Option<i64>,  // turns soft deletes on
    pub created_at: i64,
    pub updated_at: i64,
}

async fn soft_delete_example(db: &DbPool) -> AnyResult<()> {
    // Find all users (includes soft-deleted ones)
    let all_users = SoftDeleteUser::query().with_deleted().fetch_all(db).await?;

    // Find only active users (excludes soft-deleted ones)
    let active_users = SoftDeleteUser::all(db).await?;
    println!("{} total, {} active", all_users.len(), active_users.len());

    // Soft delete a user
    if let Some(user) = SoftDeleteUser::find(db, 1).await? {
        user.delete(db).await?;  // This sets deleted_at instead of removing the record
        println!("User soft-deleted");
    }

    // Restore a soft-deleted user
    let trashed = SoftDeleteUser::query()
        .with_deleted()
        .filter_eq("id", 1_i64)
        .fetch_one(db)
        .await?;
    if let Some(mut user) = trashed {
        user.restore(db).await?;  // This clears the deleted_at field
        println!("User restored");
    }

    Ok(())
}
```

`force_delete` removes the row for real.

## Connection Management

Configure database connections:

```rust,no_run
use std::time::Duration;
use toxi::prelude::*;
use toxi::db::PoolOptions;

async fn configure_database() -> AnyResult<DbPool> {
    let url = std::env::var("DATABASE_URL").unwrap_or("sqlite::memory:".to_string());

    let options = PoolOptions {
        max_connections: 10, // total, across both internal pools
        connect_timeout: Duration::from_secs(30),
        ..PoolOptions::default()
    };

    // Initialize the database connection
    Ok(DbPool::connect_with_options(&url, options).await?)
}
```

## Concrete Pool Access

`DbPool` stores concrete connection pools alongside the `AnyPool` abstraction, enabling use of PostgreSQL/MySQL/SQLite-specific features that the `Any` driver doesn't support.

### Why This Matters

The `Any` database abstraction is great for write-once-run-anywhere code, but it has limitations:

- Doesn't support `#[derive(sqlx::FromRow)]` for complex types (JSONB, arrays, custom types)
- No PostgreSQL-specific operators (JSONB queries, array operations, etc.)
- Limited type mapping for database-specific features

**Solution**: Access the concrete pool directly when you need database-specific features.

### API

```rust,no_run
# use toxi::prelude::*;
# fn demo(db: &DbPool) {
// Get the concrete pool for your database
let pg_pool = db.postgres_pool().expect("PostgreSQL required");
let mysql_pool = db.mysql_pool();  // Option<&MySqlPool>
let sqlite_pool = db.sqlite_pool();  // Option<&SqlitePool>
# }
```

### Using PostgreSQL Pool with `query_as`

```rust,no_run
use toxi::prelude::*;

#[derive(sqlx::FromRow, Serialize, Deserialize)]
struct AdminAuditLog {
    id: i64,
    admin_id: i64,
    action: String,
    target_type: String,
    old_values: Option<String>,  // JSON stored as string
    new_values: Option<String>,
    reason: Option<String>,
    created_at: i64,
}

async fn get_audit_logs(db: &DbPool) -> AnyResult<Vec<AdminAuditLog>> {
    let pg_pool = db.postgres_pool()
        .ok_or(Error::InternalServerError("PostgreSQL required".into()))?;

    // PostgreSQL's own $1 placeholders on the concrete pool
    let logs = query_as::<_, AdminAuditLog>(
        "SELECT * FROM admin_audit_logs ORDER BY created_at DESC LIMIT $1 OFFSET $2"
    )
    .bind(20i64)
    .bind(0i64)
    .fetch_all(pg_pool)
    .await?;
    Ok(logs)
}
```

### Convenience Methods

For common patterns, `DbPool` provides typed query helpers. They run on the
PostgreSQL pool, so the SQL uses `$1` placeholders and the call is an error on
MySQL or SQLite:

```rust,no_run
# use toxi::prelude::*;
# #[derive(sqlx::FromRow)] struct User { id: i64, email: String }
# async fn demo(db: &DbPool) -> AnyResult<()> {
// fetch_all_as - fetch all rows as typed struct
let users: Vec<User> = db.fetch_all_as(
    "SELECT * FROM users WHERE status = $1",
    |q| q.bind("active")
).await?;

// fetch_optional_as - fetch one row or None
let user: Option<User> = db.fetch_optional_as(
    "SELECT * FROM users WHERE email = $1",
    |q| q.bind("user@example.com")
).await?;

// fetch_one_as - fetch one row or error
let user: User = db.fetch_one_as(
    "SELECT * FROM users WHERE id = $1",
    |q| q.bind(123i64)
).await?;
# Ok(()) }
```

### Trade-offs

**Connection Usage**: `DbPool` holds two connection pools for every backend:
1. `AnyPool`, which the `Database` trait and the ORM run on
2. the concrete pool (`PgPool`, `MySqlPool` or `SqlitePool`) for escape hatch access

They share one budget: `PoolOptions::max_connections` is the total split
between them, not a figure per pool. A transaction from `begin_transaction`
runs on the `AnyPool` and does not cover work done on the concrete pool.

## Error Handling

Handle database errors appropriately:

```rust,no_run
# use toxi::prelude::*;
# #[derive(Model, sqlx::FromRow)]
# #[model(table = "users")]
# pub struct User { pub id: i64, pub email: String, pub name: String, pub created_at: i64, pub updated_at: i64 }
async fn error_handling_example(db: &DbPool) -> Result<()> {
    match User::find(db, 999999).await {
        Ok(Some(user)) => {
            println!("Found user: {}", user.name);
        }
        Ok(None) => {
            println!("User not found");
        }
        Err(e) => {
            // the detail goes to the log; a 500 shows only its status to clients
            eprintln!("Database error: {}", e);
            return Err(Error::InternalServerError(e.to_string()));
        }
    }

    // or let the ORM say "not found"
    match User::find_or_fail(db, 999999).await {
        Ok(user) => println!("Found user: {}", user.name),
        Err(OrmError::NotFound { model, id }) => println!("no {model} with id {id}"),
        Err(e) => return Err(Error::InternalServerError(e.to_string())),
    }

    Ok(())
}
```

## Performance Considerations

1. **Use Indexes**: Add database indexes for frequently queried fields
2. **Batch Operations**: Use batch operations when possible
3. **Connection Pooling**: Use connection pooling for better performance
4. **N+1 Queries**: Be aware of N+1 query problems with relationships
5. **Caching**: Consider caching frequently accessed data

## Security Considerations

1. **SQL Injection**: The ORM and `toxi::db::query` bind values as parameters; never `format!` user input into SQL you pass to `execute` or `query`
2. **Input Validation**: Always validate input before saving to the database
3. **Access Control**: Implement proper access control for database operations
4. **Data Encryption**: Consider encrypting sensitive data at rest

## Summary

The Toxi ORM provides a comprehensive solution for database operations:

- Define models with the `Model` derive macro
- Perform CRUD operations with type safety
- Define and work with relationships
- Handle migrations for schema management
- Add validation to models
- Use transactions for data consistency
- Support for soft deletes
- Proper error handling and security considerations

The ORM abstracts away the complexity of raw SQL while providing the flexibility to execute custom queries when needed.