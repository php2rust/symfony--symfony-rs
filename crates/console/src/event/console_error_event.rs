//! Port of Symfony\Component\Console\Event\ConsoleErrorEvent.php: an
//! exception or error a command (or the application) threw; listeners
//! can replace it or set the exit code.
//!
//! `setExitCode()` also sets the error's code, as PHP does through
//! reflection. Only a `ConsoleError::Thrown` holds a code: on Console's
//! own exceptions the code stays 0 and only the event's exit code
//! changes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Event/ConsoleErrorEvent.php

use super::console_event::{ConsoleEvent, console_event_object};
use crate::exception::ConsoleError;

/// `ConsoleErrorEvent`.
pub struct ConsoleErrorEvent {
    base: ConsoleEvent,
    error: ConsoleError,
    exit_code: Option<i64>,
}

console_event_object!(
    ConsoleErrorEvent,
    "Symfony\\Component\\Console\\Event\\ConsoleErrorEvent"
);

impl ConsoleErrorEvent {
    /// `new ConsoleErrorEvent($input, $output, $error, $command)`: `base`
    /// holds the input, output and command.
    pub fn new(base: ConsoleEvent, error: ConsoleError) -> Self {
        Self {
            base,
            error,
            exit_code: None,
        }
    }

    /// `getError()`.
    pub fn get_error(&self) -> &ConsoleError {
        &self.error
    }

    /// `setError($error)`.
    pub fn set_error(&mut self, error: ConsoleError) {
        self.error = error;
    }

    /// `setExitCode($exitCode)`.
    pub fn set_exit_code(&mut self, exit_code: i64) {
        self.exit_code = Some(exit_code);
        if let ConsoleError::Thrown(thrown) = &mut self.error {
            thrown.code = exit_code;
        }
    }

    /// `getExitCode()`.
    pub fn get_exit_code(&self) -> i64 {
        self.exit_code.unwrap_or_else(|| match self.error.code() {
            0 => 1,
            code => code,
        })
    }

    /// The event's parts and its error.
    pub fn into_parts(self) -> (ConsoleEvent, ConsoleError) {
        (self.base, self.error)
    }
}
