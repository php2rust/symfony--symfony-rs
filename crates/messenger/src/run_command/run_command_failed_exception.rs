//! Port of Symfony\Component\Console\Exception\RunCommandFailedException.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Exception/RunCommandFailedException.php

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_error_handler::Throwable as FlattenThrowable;

use super::RunCommandContext;
use crate::exception::{FlattenRef, Throwable, ThrowableInterface, builtin_is_a};

/// The class.
const CLASS: &str = "Symfony\\Component\\Console\\Exception\\RunCommandFailedException";

/// Its console parents (`RuntimeException`, `ExceptionInterface`).
const CONSOLE_PARENTS: [&str; 2] = [
    "Symfony\\Component\\Console\\Exception\\RuntimeException",
    "Symfony\\Component\\Console\\Exception\\ExceptionInterface",
];

/// `\Throwable|string $exception`.
#[derive(Debug, Clone)]
pub enum FailedWith {
    /// The exception the command threw.
    Throwable(Throwable),
    /// A message.
    Message(String),
}

/// `RunCommandFailedException`: the command failed, with its context.
#[derive(Debug, Clone)]
pub struct RunCommandFailedException {
    message: PhpString,
    code: i64,
    previous: Option<Throwable>,
    /// `$context`.
    pub context: RunCommandContext,
}

impl RunCommandFailedException {
    /// `new RunCommandFailedException($exception, $context)`: the message
    /// of the exception (or the message given), its code if it is an
    /// int (else 0), and the exception as the previous one.
    pub fn new(exception: FailedWith, context: RunCommandContext) -> Self {
        match exception {
            FailedWith::Throwable(exception) => Self {
                message: exception.message(),
                code: match exception.code() {
                    Value::Int(code) => code,
                    _ => 0,
                },
                previous: Some(exception),
                context,
            },
            FailedWith::Message(message) => Self {
                message: message.into(),
                code: 0,
                previous: None,
                context,
            },
        }
    }

    /// `getCode()`.
    pub const fn get_code(&self) -> i64 {
        self.code
    }
}

impl ThrowableInterface for RunCommandFailedException {
    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> Value {
        Value::Int(self.code)
    }

    fn previous(&self) -> Option<Throwable> {
        self.previous.clone()
    }

    fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class == CLASS
            || CONSOLE_PARENTS.contains(&class)
            || builtin_is_a("RuntimeException", class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

impl FlattenThrowable for RunCommandFailedException {
    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> Value {
        Value::Int(self.code)
    }

    fn previous(&self) -> Option<Box<dyn FlattenThrowable + '_>> {
        self.previous
            .as_ref()
            .map(|p| Box::new(FlattenRef(p.as_flatten_throwable())) as Box<dyn FlattenThrowable>)
    }
}
