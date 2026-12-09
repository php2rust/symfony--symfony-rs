//! The exceptions dom-crawler throws: PHP's `\InvalidArgumentException`
//! and `\LogicException`, and those of the code it calls.
//!
//! Upstream: none

use std::fmt;

use crate::dom::DomException;

/// An exception, with upstream's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `\InvalidArgumentException`.
    InvalidArgument(String),
    /// `\LogicException`.
    Logic(String),
    /// A `CssSelector` `ExceptionInterface` from `filter()` and friends.
    CssSelector(String),
    /// A `\DOMException`.
    Dom(DomException),
    /// PHP's `\TypeError` for an argument of the wrong type.
    Type(String),
    /// PHPUnit's `ExpectationFailedException`, from a test constraint.
    ExpectationFailed(String),
}

impl Error {
    /// `$e->getMessage()`.
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::InvalidArgument(m)
            | Self::Logic(m)
            | Self::CssSelector(m)
            | Self::Type(m)
            | Self::ExpectationFailed(m) => m,
            Self::Dom(e) => &e.message,
        }
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::InvalidArgument(message.into())
    }

    pub(crate) fn logic(message: impl Into<String>) -> Self {
        Self::Logic(message.into())
    }

    pub(crate) fn empty_list() -> Self {
        Self::invalid("The current node list is empty.")
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Error {}

impl From<DomException> for Error {
    fn from(e: DomException) -> Self {
        Self::Dom(e)
    }
}

impl From<symfony_css_selector::Exception> for Error {
    fn from(e: symfony_css_selector::Exception) -> Self {
        Self::CssSelector(e.to_string())
    }
}
