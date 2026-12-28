//! Port of the `Symfony\Component\BrowserKit\Exception` classes, and the
//! other exceptions a browser passes on.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Exception/BadMethodCallException.php Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/JsonException.php Exception/LogicException.php Exception/RuntimeException.php Exception/UnexpectedValueException.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

/// An exception, with upstream's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `BadMethodCallException`.
    BadMethodCall(String),
    /// `InvalidArgumentException`.
    InvalidArgument(String),
    /// `JsonException`, with the code of PHP's `\JsonException`.
    Json { message: String, code: i64 },
    /// `LogicException`.
    Logic(String),
    /// `RuntimeException`.
    Runtime(String),
    /// `UnexpectedValueException`.
    UnexpectedValue(String),
    /// What dom-crawler threw (a link, form or selector the page lacks).
    DomCrawler(symfony_dom_crawler::Error),
    /// PHPUnit's `ExpectationFailedException`, from a test constraint.
    ExpectationFailed(String),
    /// Any other PHP exception, such as one thrown by the application a
    /// browser sends its requests to.
    Thrown(Thrown),
}

impl Error {
    /// The PHP class of the exception.
    #[must_use]
    pub fn class(&self) -> &str {
        match self {
            Self::BadMethodCall(_) => {
                "Symfony\\Component\\BrowserKit\\Exception\\BadMethodCallException"
            }
            Self::InvalidArgument(_) => {
                "Symfony\\Component\\BrowserKit\\Exception\\InvalidArgumentException"
            }
            Self::Json { .. } => "Symfony\\Component\\BrowserKit\\Exception\\JsonException",
            Self::Logic(_) => "Symfony\\Component\\BrowserKit\\Exception\\LogicException",
            Self::Runtime(_) => "Symfony\\Component\\BrowserKit\\Exception\\RuntimeException",
            Self::UnexpectedValue(_) => {
                "Symfony\\Component\\BrowserKit\\Exception\\UnexpectedValueException"
            }
            Self::DomCrawler(symfony_dom_crawler::Error::InvalidArgument(_)) => {
                "InvalidArgumentException"
            }
            Self::DomCrawler(symfony_dom_crawler::Error::Logic(_)) => "LogicException",
            Self::DomCrawler(symfony_dom_crawler::Error::CssSelector(_)) => {
                "Symfony\\Component\\CssSelector\\Exception\\SyntaxErrorException"
            }
            Self::DomCrawler(symfony_dom_crawler::Error::Dom(_)) => "DOMException",
            Self::DomCrawler(symfony_dom_crawler::Error::Type(_)) => "TypeError",
            Self::DomCrawler(symfony_dom_crawler::Error::ExpectationFailed(_))
            | Self::ExpectationFailed(_) => "PHPUnit\\Framework\\ExpectationFailedException",
            Self::Thrown(e) => &e.class,
        }
    }

    /// `$e->getMessage()`.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::BadMethodCall(m)
            | Self::InvalidArgument(m)
            | Self::Json { message: m, .. }
            | Self::Logic(m)
            | Self::Runtime(m)
            | Self::UnexpectedValue(m)
            | Self::ExpectationFailed(m) => m.clone(),
            Self::DomCrawler(e) => e.message().to_owned(),
            Self::Thrown(e) => e.message.to_string(),
        }
    }

    /// Whether the exception is a `Symfony\Component\BrowserKit\Exception\ExceptionInterface`.
    #[must_use]
    pub fn is_browser_kit(&self) -> bool {
        matches!(
            self,
            Self::BadMethodCall(_)
                | Self::InvalidArgument(_)
                | Self::Json { .. }
                | Self::Logic(_)
                | Self::Runtime(_)
                | Self::UnexpectedValue(_)
        )
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for Error {}

impl From<symfony_dom_crawler::Error> for Error {
    fn from(e: symfony_dom_crawler::Error) -> Self {
        Self::DomCrawler(e)
    }
}

impl From<Thrown> for Error {
    fn from(e: Thrown) -> Self {
        Self::Thrown(e)
    }
}
