# Sequelize -> Toxi ORM Cookbook

This cookbook maps common Sequelize model patterns to `toxi-db` + `#[derive(Model)]`. A model needs sqlx's `FromRow` derive next to `Model`, and `sqlx` as a direct dependency.

## Model mapping

Sequelize:

- `tableName` -> `#[model(table = "...")]`
- `timestamps: true` -> include `created_at: i64`, `updated_at: i64`
- `paranoid`/soft delete -> include `deleted_at: Option<i64>`

Toxi example:

```rust
use sqlx::FromRow;
use toxi_db::Model;

#[derive(Model, FromRow, Debug, Clone)]
#[model(table = "ctf_events")]
pub struct CtfEvent {
    pub id: i64,
    pub title: String,
    pub state: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}
```

## CRUD mapping

- `Model.create(...)` -> `model.create(&db).await?` (does not read the generated id back)
- `Model.findByPk(id)` -> `MyModel::find(&db, id).await?` (`Option`), or `find_or_fail`
- `instance.save()` -> `model.save_checked(&db).await?` (runs `#[validate]` rules first)
- `instance.destroy()` -> `model.delete(&db).await?` (soft delete when the model has `deleted_at`)

## Query mapping

- `where` -> `MyModel::query().filter_eq("col", value)`
- `order` -> `.order_by("created_at", SortDirection::Desc)`
- `limit/offset` -> `.paginate(Pagination::from_page(page, per_page)?)`

## Associations

Use relation helpers in `toxi_db::relations`:

- `HasMany`
- `HasOne`
- `BelongsTo`

Each has an `eager_load` that fetches the related rows for a list of parents in one query; use it on N+1-sensitive paths.

## Keep raw SQL where needed

For complex analytics SQL, preserve SQL and execute via db query APIs first, then optimize later.

## Migration sequence

1. Port models without changing table schema.
2. Port read queries.
3. Port writes with transaction tests.
4. Port background-job database paths.
