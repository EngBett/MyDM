use serde::Serialize;
use specta::Type;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    #[error("HTTP {status}: {message}")]
    Http { status: u16, message: String },
    #[error("network error: {0}")]
    Network(String),
    /// The remote file changed since the download started (ETag/Last-Modified/size).
    #[error("the file changed on the server since the download started; restart it to download the new version")]
    RemoteChanged,
    #[error("This video is DRM-protected and can't be downloaded")]
    Drm,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("{0}")]
    Media(String),
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Other(String),
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        // reqwest errors can embed the URL; strip query strings so tokens don't leak into logs.
        let e = e.without_url();
        if let Some(s) = e.status() {
            Error::Http { status: s.as_u16(), message: s.canonical_reason().unwrap_or("").into() }
        } else {
            Error::Network(e.to_string())
        }
    }
}

impl From<anyhow::Error> for Error {
    fn from(e: anyhow::Error) -> Self {
        Error::Other(e.to_string())
    }
}

impl From<sqlx::migrate::MigrateError> for Error {
    fn from(e: sqlx::migrate::MigrateError) -> Self {
        Error::Other(format!("migration: {e}"))
    }
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::NotFound(_) => "not_found",
            Error::Invalid(_) => "invalid",
            Error::Http { .. } => "http",
            Error::Network(_) => "network",
            Error::RemoteChanged => "remote_changed",
            Error::Drm => "drm",
            Error::Io(_) => "io",
            Error::Db(_) => "db",
            Error::Media(_) => "media",
            Error::Cancelled => "cancelled",
            Error::Other(_) => "other",
        }
    }
}

/// What commands return to the frontend on failure.
#[derive(Debug, Serialize, Type)]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl From<Error> for CommandError {
    fn from(e: Error) -> Self {
        CommandError { code: e.code().into(), message: e.to_string() }
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
