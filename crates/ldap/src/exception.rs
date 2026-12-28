//! Port of the exceptions of symfony/ldap (`Exception/*.php`), with the
//! other exceptions its classes throw (an options-resolver exception for
//! bad options, `\BadMethodCallException`, ...).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Exception/ExceptionInterface.php Exception/LdapException.php Exception/ConnectionException.php Exception/AlreadyExistsException.php Exception/ConnectionTimeoutException.php Exception/DriverNotFoundException.php Exception/InvalidCredentialsException.php Exception/InvalidSearchCredentialsException.php Exception/NotBoundException.php Exception/UpdateOperationException.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

/// `ExceptionInterface::class`.
pub const EXCEPTION_INTERFACE: &str = "Symfony\\Component\\Ldap\\Exception\\ExceptionInterface";

const NAMESPACE: &str = "Symfony\\Component\\Ldap\\Exception\\";

/// The class of an [`Error`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class {
    /// `LdapException` (extends `\RuntimeException`).
    Ldap,
    /// `ConnectionException` (extends `\RuntimeException`).
    Connection,
    /// `AlreadyExistsException` (extends `ConnectionException`).
    AlreadyExists,
    /// `ConnectionTimeoutException` (extends `ConnectionException`).
    ConnectionTimeout,
    /// `InvalidCredentialsException` (extends `ConnectionException`).
    InvalidCredentials,
    /// `InvalidSearchCredentialsException` (extends
    /// `InvalidCredentialsException`).
    InvalidSearchCredentials,
    /// `DriverNotFoundException` (extends `\RuntimeException`).
    DriverNotFound,
    /// `NotBoundException` (extends `\RuntimeException`).
    NotBound,
    /// `UpdateOperationException` (extends `LdapException`).
    UpdateOperation,
    /// An exception of symfony/options-resolver.
    OptionsResolver(symfony_options_resolver::exception::Class),
    /// Any other class, by name (`BadMethodCallException`, ...), as
    /// `instanceof` sees it with its parents.
    Other {
        /// The class name.
        class: String,
        /// The parent classes and interfaces.
        parents: Vec<String>,
    },
}

impl Class {
    /// The class name, as `$e::class` gives it.
    pub fn name(&self) -> String {
        let short = match self {
            Self::Ldap => "LdapException",
            Self::Connection => "ConnectionException",
            Self::AlreadyExists => "AlreadyExistsException",
            Self::ConnectionTimeout => "ConnectionTimeoutException",
            Self::InvalidCredentials => "InvalidCredentialsException",
            Self::InvalidSearchCredentials => "InvalidSearchCredentialsException",
            Self::DriverNotFound => "DriverNotFoundException",
            Self::NotBound => "NotBoundException",
            Self::UpdateOperation => "UpdateOperationException",
            Self::OptionsResolver(class) => return class.name().to_owned(),
            Self::Other { class, .. } => return class.clone(),
        };
        format!("{NAMESPACE}{short}")
    }

    /// The parent classes and interfaces, nearest first.
    fn parents(&self) -> Vec<String> {
        let ours = |names: &[&str]| -> Vec<String> {
            let mut parents: Vec<String> = names
                .iter()
                .map(|n| {
                    if n.starts_with('\\') {
                        n.trim_start_matches('\\').to_owned()
                    } else {
                        format!("{NAMESPACE}{n}")
                    }
                })
                .collect();
            parents.push(EXCEPTION_INTERFACE.to_owned());
            parents.push("Exception".to_owned());
            parents.push("Throwable".to_owned());
            parents
        };
        match self {
            Self::Ldap | Self::Connection | Self::DriverNotFound | Self::NotBound => {
                ours(&["\\RuntimeException"])
            }
            Self::AlreadyExists | Self::ConnectionTimeout | Self::InvalidCredentials => {
                ours(&["ConnectionException", "\\RuntimeException"])
            }
            Self::InvalidSearchCredentials => ours(&[
                "InvalidCredentialsException",
                "ConnectionException",
                "\\RuntimeException",
            ]),
            Self::UpdateOperation => ours(&["LdapException", "\\RuntimeException"]),
            Self::OptionsResolver(_) => Vec::new(),
            Self::Other { parents, .. } => parents.clone(),
        }
    }
}

/// An exception thrown by symfony/ldap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// Its class.
    pub class: Class,
    /// `getMessage()`.
    pub message: String,
    /// `getCode()`.
    pub code: i64,
}

impl Error {
    /// `new $class($message)`.
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
        }
    }

    /// `new $class()`: an empty message.
    pub fn empty(class: Class) -> Self {
        Self::new(class, "")
    }

    /// `new $class(..., $code)`.
    #[must_use]
    pub const fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    /// `new \$class($message)` for a PHP class outside this component.
    pub fn php(class: &str, parents: &[&str], message: impl Into<String>) -> Self {
        Self::new(
            Class::Other {
                class: class.to_owned(),
                parents: parents.iter().map(|p| (*p).to_owned()).collect(),
            },
            message,
        )
    }

    /// `$e instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if let Class::OptionsResolver(resolver) = &self.class {
            return resolver.name() == class
                || (class == "Symfony\\Component\\OptionsResolver\\Exception\\ExceptionInterface"
                    && resolver.is_exception_interface())
                || (class
                    == "Symfony\\Component\\OptionsResolver\\Exception\\InvalidArgumentException"
                    && resolver.is_invalid_argument())
                || (class == "InvalidArgumentException" && resolver.is_invalid_argument())
                || (class == "LogicException" && resolver.is_logic())
                || (class == "RuntimeException" && resolver.is_runtime())
                || (class == "Exception" && resolver.is_exception())
                || class == "Throwable";
        }
        self.class.name() == class || self.class.parents().iter().any(|p| p == class)
    }

    /// The exception as PHP throws it.
    pub fn to_thrown(&self) -> Thrown {
        Thrown::new(self.class.name(), self.message.as_str(), self.code)
    }
}

impl From<symfony_options_resolver::exception::Error> for Error {
    fn from(error: symfony_options_resolver::exception::Error) -> Self {
        Self::new(
            Class::OptionsResolver(error.class().clone()),
            error.message().to_string_lossy().into_owned(),
        )
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}
