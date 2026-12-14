//! Port of Symfony\Component\Console\Event\ConsoleSignalEvent.php: the
//! event when the application receives a signal.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Event/ConsoleSignalEvent.php

use super::console_event::{ConsoleEvent, console_event_object};
use crate::exception::{ConsoleError, Result};

/// `ConsoleSignalEvent`.
pub struct ConsoleSignalEvent {
    base: ConsoleEvent,
    handling_signal: i64,
    exit_code: Option<i64>,
}

console_event_object!(
    ConsoleSignalEvent,
    "Symfony\\Component\\Console\\Event\\ConsoleSignalEvent"
);

impl ConsoleSignalEvent {
    /// `new ConsoleSignalEvent($command, $input, $output,
    /// $handlingSignal, $exitCode)`: `base` holds the command; `None` is
    /// `false`.
    pub fn new(base: ConsoleEvent, handling_signal: i64, exit_code: Option<i64>) -> Self {
        Self {
            base,
            handling_signal,
            exit_code,
        }
    }

    /// `getHandlingSignal()`.
    pub fn get_handling_signal(&self) -> i64 {
        self.handling_signal
    }

    /// `setExitCode($exitCode)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` outside 0 to 255.
    pub fn set_exit_code(&mut self, exit_code: i64) -> Result<()> {
        self.exit_code = Some(checked_exit_code(exit_code)?);
        Ok(())
    }

    /// `abortExit()`.
    pub fn abort_exit(&mut self) {
        self.exit_code = None;
    }

    /// `getExitCode()`: `None` is `false`.
    pub fn get_exit_code(&self) -> Option<i64> {
        self.exit_code
    }
}

/// The check `setExitCode()` makes.
pub(crate) fn checked_exit_code(exit_code: i64) -> Result<i64> {
    if !(0..=255).contains(&exit_code) {
        return Err(ConsoleError::Other {
            class: "InvalidArgumentException".to_owned(),
            message: "Exit code must be between 0 and 255.".to_owned(),
        });
    }
    Ok(exit_code)
}
