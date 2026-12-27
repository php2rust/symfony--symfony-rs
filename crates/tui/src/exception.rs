//! The exceptions of symfony/tui.
//!
//! `ExceptionInterface` is the [`Exception`] type itself; each PHP class is
//! one of its variants.
//!
//! Upstream: symfony/tui Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/OutOfBoundsException.php Exception/RenderException.php Exception/RuntimeException.php

use std::fmt;

/// `Exception\RenderException`: a rendered line wider than the terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderException {
    message: String,
    line_number: i64,
    line_width: i64,
    terminal_width: i64,
}

impl RenderException {
    /// `new RenderException($message, $lineNumber, $lineWidth, $terminalWidth)`.
    pub fn new(
        message: impl Into<String>,
        line_number: i64,
        line_width: i64,
        terminal_width: i64,
    ) -> Self {
        Self {
            message: message.into(),
            line_number,
            line_width,
            terminal_width,
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getLineNumber()`.
    pub fn get_line_number(&self) -> i64 {
        self.line_number
    }

    /// `getLineWidth()`.
    pub fn get_line_width(&self) -> i64 {
        self.line_width
    }

    /// `getTerminalWidth()`.
    pub fn get_terminal_width(&self) -> i64 {
        self.terminal_width
    }
}

/// An exception of symfony/tui (`Exception\ExceptionInterface`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Exception {
    /// `Exception\InvalidArgumentException`.
    InvalidArgument(String),
    /// `Exception\LogicException`.
    Logic(String),
    /// `Exception\OutOfBoundsException`.
    OutOfBounds(String),
    /// `Exception\RuntimeException`.
    Runtime(String),
    /// `Exception\RenderException` (a `RuntimeException`).
    Render(RenderException),
}

impl Exception {
    /// `getMessage()`.
    pub fn message(&self) -> &str {
        match self {
            Self::InvalidArgument(message)
            | Self::Logic(message)
            | Self::OutOfBounds(message)
            | Self::Runtime(message) => message,
            Self::Render(e) => e.message(),
        }
    }

    /// The full class name, as `$e::class` gives it.
    pub fn class(&self) -> &'static str {
        match self {
            Self::InvalidArgument(_) => {
                "Symfony\\Component\\Tui\\Exception\\InvalidArgumentException"
            }
            Self::Logic(_) => "Symfony\\Component\\Tui\\Exception\\LogicException",
            Self::OutOfBounds(_) => "Symfony\\Component\\Tui\\Exception\\OutOfBoundsException",
            Self::Runtime(_) => "Symfony\\Component\\Tui\\Exception\\RuntimeException",
            Self::Render(_) => "Symfony\\Component\\Tui\\Exception\\RenderException",
        }
    }

    /// Whether `$e instanceof RuntimeException` (a render exception is one).
    pub fn is_runtime(&self) -> bool {
        matches!(self, Self::Runtime(_) | Self::Render(_))
    }
}

impl fmt::Display for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Exception {}

impl From<RenderException> for Exception {
    fn from(e: RenderException) -> Self {
        Self::Render(e)
    }
}

/// A result whose error is a symfony/tui [`Exception`].
pub type Result<T, E = Exception> = std::result::Result<T, E>;
