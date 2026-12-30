//! The app's own error. One `From` impl and handlers can return
//! `Result<Response, BoardError>`.
//!
//! `AnyResult` needs no impl at all, but anything that is not already a
//! `toxi::Error` comes out as a 500, so errors with a status of their own
//! go through here.

use toxi::prelude::*;

#[derive(Debug, thiserror::Error)]
pub enum BoardError {
    #[error("sign in first")]
    NotSignedIn,
    #[error("that name is taken")]
    NameTaken,
    #[error("wrong name or password")]
    BadCredentials,
    #[error("{0}")]
    Invalid(String),
    #[error("no {0} with that id")]
    Missing(&'static str),
    #[error("{0}")]
    Full(String),
    #[error("slow down, try again in a minute")]
    TooFast,
    #[error("database: {0}")]
    Db(#[from] toxi::db::sqlx::Error),
    #[error("template: {0}")]
    Template(#[from] toxi::template::TemplateError),
    #[error("hashing: {0}")]
    Hash(String),
    #[error("storing the file: {0}")]
    Io(#[from] std::io::Error),
}

impl From<BoardError> for Error {
    fn from(e: BoardError) -> Error {
        match e {
            BoardError::NotSignedIn | BoardError::BadCredentials => {
                Error::Unauthorized(e.to_string())
            }
            BoardError::NameTaken => Error::Conflict(e.to_string()),
            BoardError::Invalid(ref m) => Error::Validation(m.clone()),
            BoardError::Missing(_) => Error::NotFound(e.to_string()),
            BoardError::Full(ref m) => Error::Forbidden(m.clone()),
            BoardError::TooFast => Error::RateLimited(e.to_string()),
            BoardError::Db(_)
            | BoardError::Template(_)
            | BoardError::Hash(_)
            | BoardError::Io(_) => Error::internal(e),
        }
    }
}

pub type BoardResult<T> = std::result::Result<T, BoardError>;
