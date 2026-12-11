//! Port of Symfony\Component\Security\Csrf\Exception\TokenNotFoundException.php,
//! with the symfony/security-core and PHP exceptions this component throws.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-csrf Exception/TokenNotFoundException.php

use std::fmt;

use symfony_http_foundation::exception::Error as HttpFoundationError;

/// `Symfony\Component\Security\Csrf\Exception\TokenNotFoundException`.
pub const TOKEN_NOT_FOUND: &str =
    "Symfony\\Component\\Security\\Csrf\\Exception\\TokenNotFoundException";
/// `Symfony\Component\Security\Core\Exception\RuntimeException`.
pub const CORE_RUNTIME: &str = "Symfony\\Component\\Security\\Core\\Exception\\RuntimeException";
/// `Symfony\Component\Security\Core\Exception\InvalidArgumentException`.
pub const CORE_INVALID_ARGUMENT: &str =
    "Symfony\\Component\\Security\\Core\\Exception\\InvalidArgumentException";
/// `Symfony\Component\Security\Core\Exception\ExceptionInterface`.
pub const CORE_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Exception\\ExceptionInterface";

/// An exception of this component.
#[derive(Debug, Clone)]
pub enum Error {
    /// `TokenNotFoundException` (a security-core `RuntimeException`).
    TokenNotFound(String),
    /// security-core's `InvalidArgumentException`.
    InvalidArgument(String),
    /// PHP's `\InvalidArgumentException`.
    PhpInvalidArgument(String),
    /// What symfony/http-foundation threw (no session, a request that
    /// cannot be read).
    HttpFoundation(HttpFoundationError),
    /// What PHP's session functions threw, or `random_bytes()`'s
    /// `\Random\RandomException`: the class and the message.
    Php(&'static str, String),
}

impl Error {
    /// The class name, as `$e::class` gives it.
    pub fn class_name(&self) -> String {
        match self {
            Self::TokenNotFound(_) => TOKEN_NOT_FOUND.to_owned(),
            Self::InvalidArgument(_) => CORE_INVALID_ARGUMENT.to_owned(),
            Self::PhpInvalidArgument(_) => "InvalidArgumentException".to_owned(),
            Self::HttpFoundation(e) => e.class().name().to_owned(),
            Self::Php(class, _) => (*class).to_owned(),
        }
    }

    /// `$e->getMessage()`.
    pub fn message(&self) -> String {
        match self {
            Self::TokenNotFound(m)
            | Self::InvalidArgument(m)
            | Self::PhpInvalidArgument(m)
            | Self::Php(_, m) => m.clone(),
            Self::HttpFoundation(e) => e.message().to_string_lossy().into_owned(),
        }
    }

    /// `$e instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let ancestry: &[&str] = match self {
            Self::TokenNotFound(_) => &[
                TOKEN_NOT_FOUND,
                CORE_RUNTIME,
                CORE_EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::InvalidArgument(_) => &[
                CORE_INVALID_ARGUMENT,
                CORE_EXCEPTION_INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::PhpInvalidArgument(_) => &[
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::HttpFoundation(e) => return e.is_a(class),
            Self::Php(own, _) => return *own == class || class == "Throwable",
        };
        ancestry.contains(&class)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class_name(), self.message())
    }
}

impl std::error::Error for Error {}

impl From<HttpFoundationError> for Error {
    fn from(error: HttpFoundationError) -> Self {
        Self::HttpFoundation(error)
    }
}
