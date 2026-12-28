# Unified File Storage API

Toxi's storage crate gives you one `Storage` trait with two built-in
backends, the local filesystem and S3 (which also covers S3-compatible
services such as DigitalOcean Spaces, MinIO and Cloudflare R2). Anything
else, Cloudinary or ImageKit for example, is a small trait impl of your own.
The code that uploads files stays the same whichever backend is behind it.

## Setup & Configuration

Disks are registered by name on the process-wide `STORAGE` manager, once at
startup. Nothing is registered until you do it: a call before then is a
`StorageError::Other`, not a silent write somewhere unexpected.

```rust,no_run
use std::sync::Arc;
use toxi::storage::{LocalStorage, STORAGE};
# async fn boot() -> toxi::storage::Result<()> {

// Add disks to the storage manager on application boot
STORAGE.add_disk("local", Arc::new(LocalStorage::new("uploads/")?)).await;

// Set the default disk ("local" is already the default name)
STORAGE.set_default("local").await;
# Ok(()) }
```

## Basic Usage

With a default disk registered, `StorageFacade` works on it from anywhere in
your application without passing state around.

```rust
use toxi::storage::StorageFacade as Storage;
use bytes::Bytes;

async fn upload_avatar(user_id: i64, data: Bytes) -> Result<String, toxi::storage::StorageError> {
    let path = format!("avatars/{}.png", user_id);
    
    // Store file
    let file = Storage::put(&path, data).await?;
    
    // Local disks have no URL; S3 has one when the config sets public_url
    Ok(file.url.unwrap_or(path))
}

async fn download_file(path: &str) -> Result<Bytes, toxi::storage::StorageError> {
    // Read file from default disk
    Storage::get(path).await
}

async fn remove_avatar(user_id: i64) -> Result<(), toxi::storage::StorageError> {
    let path = format!("avatars/{}.png", user_id);
    
    // delete() is NotFound for a missing file, so check first
    if Storage::exists(&path).await? {
        Storage::delete(&path).await?;
    }
    
    Ok(())
}
# let _ = (upload_avatar, download_file, remove_avatar);
```

Paths are checked on every call: an empty path, a null byte, an absolute
path or any `..` part is `StorageError::InvalidPath`. Do not use a filename
from a request as the path; `toxi::storage::validation::generate_filename`
makes one, and `FileValidator` checks size, MIME type and extension. Files
are read and written whole, in memory.

## Cloud Storage Integrations

Because the rest of your code only talks to `StorageFacade` or a
`dyn Storage`, moving from local disk to the cloud is a change at startup,
not throughout the application.

### AWS S3 / DigitalOcean Spaces

Toxi includes built-in support for S3-compatible APIs.

```toml
# Cargo.toml
toxi = { version = "4", features = ["storage-s3"] }
```

```rust,no_run
use std::sync::Arc;
use bytes::Bytes;
use toxi::storage::{s3::S3Config, S3Storage, StorageFacade as Storage, STORAGE};
# async fn boot(pdf_bytes: Bytes) -> toxi::storage::Result<()> {

let s3_config = S3Config::new("my-bucket", "us-east-1")
    // for DigitalOcean, MinIO or Cloudflare R2
    .with_endpoint("https://nyc3.digitaloceanspaces.com")
    .with_public_url("https://cdn.example.com");

STORAGE.add_disk("s3", Arc::new(S3Storage::new(s3_config).await?)).await;

// Switch default disk to S3
STORAGE.set_default("s3").await;

// This will now upload directly to your S3 bucket
Storage::put("documents/invoice.pdf", pdf_bytes).await?;
# Ok(()) }
```

Credentials are not part of `S3Config`. They come from the standard AWS
chain: `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`, a profile, or an
instance role. `S3Storage::from_client` takes an SDK client you built
yourself when you need more control.

### Writing Custom Integrations (Cloudinary, ImageKit)

Implement the `Storage` trait and the rest of the application can upload to
ImageKit, Cloudinary or any other provider.

```rust
use async_trait::async_trait;
use toxi::storage::{Storage, StorageError, StoredFile, FileMetadata, Result};
use bytes::Bytes;

pub struct CloudinaryStorage {
    api_key: String,
    api_secret: String,
    cloud_name: String,
}

#[async_trait]
impl Storage for CloudinaryStorage {
    async fn put(&self, path: &str, data: Bytes) -> Result<StoredFile> {
        // POST the data to the Cloudinary API, toxi::client works for this
        let upload_url = format!("https://api.cloudinary.com/v1_1/{}/upload", self.cloud_name);
#       let _ = (&upload_url, &self.api_key, &self.api_secret);
        
        // ... (HTTP request logic) ...

        Ok(StoredFile {
            path: path.to_string(),
            size: data.len() as u64,
            mime_type: "image/jpeg".to_string(),
            url: Some("https://res.cloudinary.com/...".to_string()),
        })
    }
    
    async fn get(&self, path: &str) -> Result<Bytes> { /* ... */
#       Err(StorageError::NotFound(path.into()))
    }
    async fn delete(&self, path: &str) -> Result<()> { /* ... */
#       Err(StorageError::NotFound(path.into()))
    }
    async fn exists(&self, path: &str) -> Result<bool> { /* ... */
#       Ok(false)
    }
    async fn metadata(&self, path: &str) -> Result<FileMetadata> { /* ... */
#       Err(StorageError::NotFound(path.into()))
    }
    async fn list(&self, prefix: &str) -> Result<Vec<String>> { /* ... */
#       Ok(Vec::new())
    }
}
```

Follow the built-in backends' contract so yours can replace one: validate
the path in every method, return `StorageError::NotFound` for a missing file
from `get`, `delete` and `metadata`, and leave `url` as `None` unless the
object really is reachable there.

Once implemented, you register it like any other disk:

```rust,no_run
# use std::sync::Arc;
# use bytes::Bytes;
# use toxi::storage::{LocalStorage as CloudinaryStorage, STORAGE, StorageFacade as Storage};
# async fn boot(img_bytes: Bytes) -> toxi::storage::Result<()> {
# let cloudinary = CloudinaryStorage::new("x")?;
STORAGE.add_disk("cloudinary", Arc::new(cloudinary)).await;

// Upload explicitly using the Cloudinary disk
Storage::disk("cloudinary").await.unwrap().put("images/hero.jpg", img_bytes).await?;
# Ok(()) }
```
