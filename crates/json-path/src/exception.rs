//! The exceptions of the component.
//!
//! Upstream: symfony/json-path Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/InvalidJsonPathException.php Exception/InvalidJsonStringInputException.php Exception/JsonCrawlerException.php

use std::fmt;

/// The class of an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `InvalidArgumentException`.
    InvalidArgument,
    /// `InvalidJsonStringInputException`, an `InvalidArgumentException`.
    InvalidJsonStringInput,
    /// `InvalidJsonPathException`, a `LogicException`.
    InvalidJsonPath,
    /// `JsonCrawlerException`, a `RuntimeException`.
    JsonCrawler,
}

impl Class {
    /// The PHP class name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::InvalidArgument => {
                "Symfony\\Component\\JsonPath\\Exception\\InvalidArgumentException"
            }
            Self::InvalidJsonStringInput => {
                "Symfony\\Component\\JsonPath\\Exception\\InvalidJsonStringInputException"
            }
            Self::InvalidJsonPath => {
                "Symfony\\Component\\JsonPath\\Exception\\InvalidJsonPathException"
            }
            Self::JsonCrawler => "Symfony\\Component\\JsonPath\\Exception\\JsonCrawlerException",
        }
    }

    /// `$e instanceof $class`, for the component's classes and their
    /// parents.
    pub fn is_a(self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let parents: &[&str] = match self {
            Self::InvalidArgument => &["InvalidArgumentException", "LogicException"],
            Self::InvalidJsonStringInput => &[
                Self::InvalidArgument.name(),
                "InvalidArgumentException",
                "LogicException",
            ],
            Self::InvalidJsonPath => &["LogicException"],
            Self::JsonCrawler => &["RuntimeException"],
        };
        class.eq_ignore_ascii_case(self.name())
            || class
                .eq_ignore_ascii_case("Symfony\\Component\\JsonPath\\Exception\\ExceptionInterface")
            || class.eq_ignore_ascii_case("Exception")
            || class.eq_ignore_ascii_case("Throwable")
            || parents
                .iter()
                .any(|parent| class.eq_ignore_ascii_case(parent))
    }
}

/// An exception of the component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    class: Class,
    message: String,
    previous: Option<Box<Self>>,
}

/// A result of the component.
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// `new InvalidArgumentException($message)`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self {
            class: Class::InvalidArgument,
            message: message.into(),
            previous: None,
        }
    }

    /// `new InvalidJsonStringInputException($message)`.
    pub fn invalid_json_string_input(message: &str) -> Self {
        Self {
            class: Class::InvalidJsonStringInput,
            message: format!("Invalid JSON input: {message}."),
            previous: None,
        }
    }

    /// `new InvalidJsonPathException($message, $position)`.
    pub fn invalid_json_path(message: &str, position: Option<usize>) -> Self {
        let position = match position {
            Some(position) if position != 0 => format!(" at position {position}"),
            _ => String::new(),
        };
        Self {
            class: Class::InvalidJsonPath,
            message: format!("JSONPath syntax error{position}: {message}"),
            previous: None,
        }
    }

    /// `new JsonCrawlerException($path, $message)`.
    pub fn json_crawler(path: &str, message: &str) -> Self {
        Self {
            class: Class::JsonCrawler,
            message: format!("Error while crawling JSON with JSON path \"{path}\": {message}."),
            previous: None,
        }
    }

    /// The same exception with `$previous`.
    #[must_use]
    pub fn with_previous(mut self, previous: Self) -> Self {
        self.previous = Some(Box::new(previous));
        self
    }

    /// The class.
    pub const fn class(&self) -> Class {
        self.class
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<&Self> {
        self.previous.as_deref()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.previous
            .as_deref()
            .map(|previous| previous as &(dyn std::error::Error + 'static))
    }
}
