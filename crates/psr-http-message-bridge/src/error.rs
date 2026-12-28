//! What the factories throw: `HttpFoundation`'s exceptions, and the PSR-7
//! implementation's (PHP's own classes).
//!
//! Upstream: none

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

/// A thrown exception.
#[derive(Clone, Debug)]
pub enum Error {
    /// What `HttpFoundation` throws.
    HttpFoundation(symfony_http_foundation::exception::Error),
    /// What the PSR-7 implementation throws.
    Php(Thrown),
}

impl Error {
    /// `$e::class`.
    pub fn class(&self) -> String {
        match self {
            Self::HttpFoundation(e) => e.class().name().to_owned(),
            Self::Php(e) => e.class.clone(),
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> String {
        match self {
            Self::HttpFoundation(e) => String::from_utf8_lossy(e.message().as_bytes()).into_owned(),
            Self::Php(e) => String::from_utf8_lossy(e.message.as_bytes()).into_owned(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class(), self.message())
    }
}

impl std::error::Error for Error {}

impl From<symfony_http_foundation::exception::Error> for Error {
    fn from(e: symfony_http_foundation::exception::Error) -> Self {
        Self::HttpFoundation(e)
    }
}

impl From<Thrown> for Error {
    fn from(e: Thrown) -> Self {
        Self::Php(e)
    }
}

/// `Result` with a thrown [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
