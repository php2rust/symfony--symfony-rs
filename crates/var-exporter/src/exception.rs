//! Port of Symfony\Component\VarExporter\Exception\ExceptionInterface.php,
//! ClassNotFoundException.php, NotInstantiableTypeException.php and
//! LogicException.php: what `DeepCloner`, `Hydrator` and `Instantiator`
//! throw, with the PHP errors they let through (`\ValueError` from the
//! deepclone functions, `\Error` from a property write).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-exporter Exception/ExceptionInterface.php Exception/ClassNotFoundException.php Exception/NotInstantiableTypeException.php Exception/LogicException.php

use std::fmt;

use crate::var_exporter::Error;

/// A thrown exception: its class and message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exception {
    /// `ClassNotFoundException`: `Class "<class>" not found.`
    ClassNotFound(String),
    /// `NotInstantiableTypeException`: `Type "<type>" is not instantiable.`
    NotInstantiableType(String),
    /// `LogicException`.
    Logic(String),
    /// PHP's `\ValueError`, which is no `ExceptionInterface`.
    Value(String),
    /// PHP's `\Error` (writing a `readonly` property twice, ...).
    Error(String),
}

impl Exception {
    const NAMESPACE: &'static str = "Symfony\\Component\\VarExporter\\Exception\\";

    /// The class of the exception, as `get_class()` gives it.
    pub fn class(&self) -> String {
        match self {
            Self::ClassNotFound(_) => format!("{}ClassNotFoundException", Self::NAMESPACE),
            Self::NotInstantiableType(_) => {
                format!("{}NotInstantiableTypeException", Self::NAMESPACE)
            }
            Self::Logic(_) => format!("{}LogicException", Self::NAMESPACE),
            Self::Value(_) => "ValueError".to_owned(),
            Self::Error(_) => "Error".to_owned(),
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        match self {
            Self::ClassNotFound(m)
            | Self::NotInstantiableType(m)
            | Self::Logic(m)
            | Self::Value(m)
            | Self::Error(m) => m,
        }
    }

    /// `$e instanceof ExceptionInterface`.
    pub const fn is_component_exception(&self) -> bool {
        matches!(
            self,
            Self::ClassNotFound(_) | Self::NotInstantiableType(_) | Self::Logic(_)
        )
    }
}

impl From<Error> for Exception {
    /// The class an error message of the deepclone functions belongs to:
    /// `Type "..." is not instantiable.` for `NotInstantiableException`,
    /// `Class "..." not found.` for `ClassNotFoundException`, a message
    /// that names its `deepclone_*()` function for `\ValueError`, any other
    /// for `\Error`. Each is rethrown as upstream rethrows it.
    fn from(error: Error) -> Self {
        let message = error.0;
        if message.starts_with("Type \"") && message.ends_with("\" is not instantiable.") {
            Self::NotInstantiableType(message)
        } else if message.starts_with("Class \"") && message.ends_with("\" not found.") {
            Self::ClassNotFound(message)
        } else if message.starts_with("deepclone_") {
            Self::Value(message)
        } else {
            Self::Error(message)
        }
    }
}

impl fmt::Display for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Exception {}
