# Data and State Crates

## `toxi-db`

Key types:

- `DbPool`, `DbTransaction`
- `DatabaseType`, `PoolOptions`
- `Model` trait + `#[derive(Model)]`
- `ModelQuery`, `Pagination`, `SortDirection`, `QueryBuilder` (`build()` returns `Result<String, OrmError>`)
- portable SQL: `query()` with `execute_sql` / `fetch_all_sql` / `fetch_one_sql`, `?` placeholders rewritten per backend
- `OrmError`, `OrmResult`
- relations: `HasMany`, `HasOne`, `BelongsTo`
- migrations: `Migration`, `MigrationManager`

Golden path:

1. connect with `DbPool::connect` or `connect_with_options`
2. derive `Model` together with sqlx `FromRow`
3. query with `Model::query()` + typed filters/order/pagination
4. use `with_transaction` for multi-step writes

## `toxi-macros`

Main macro:

- `#[derive(Model)]`

Attribute forms:

- `#[model(table = "...")]` (or `table_name`), `#[model(primary_key = "...")]`
- `#[has_many(...)]`, `#[has_one(...)]`, `#[belongs_to(...)]`, each with `model`, `foreign_key` and `name`
- field validation: `#[validate(email)]`, `url`, `length(min, max)`, `range(min, max)`, `regex = "..."`, `custom = "method"`, `unique(table, column)`

The struct also needs a sqlx `FromRow` impl (derived or written by hand), and each model its own module, because the derive adds a `columns` module beside it.

Use this crate with `toxi-db` to reduce model boilerplate while keeping compile-time diagnostics.

## `toxi-cache`

Main APIs:

- trait `Cache`
- `MemoryCache`
- `RedisCache`
- `NamespacedCache`

Use for caching read-heavy paths; `NamespacedCache` prefixes keys so one part of the app can flush only its own.

## `toxi-queue`

Main APIs:

- `Job`, `JobStatus`, `JobResult`
- `Queue`, `QueueBackend`, `MemoryBackend`
- `RedisBackend`, `PostgresBackend`
- `Worker`, `WorkerHandle`, `JobRegistry`
- `Failure`
- `QueueStats`, `StatsTracker`

Use for background jobs with selectable backends.

## `toxi-storage`

Main APIs:

- trait `Storage`
- `LocalStorage`
- `S3Storage`
- `FileValidator`, `ValidationRules`
- `StoredFile`, `FileMetadata`

Use for user uploads and object storage abstraction.
