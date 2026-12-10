//! Port of Symfony\Component\Console\Event\ConsoleTerminateEvent.php:
//! the event after a command ran, with its exit code.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Event/ConsoleTerminateEvent.php

use super::console_event::{ConsoleEvent, console_event_object};

/// `ConsoleTerminateEvent`.
pub struct ConsoleTerminateEvent {
    base: ConsoleEvent,
    exit_code: i64,
    interrupting_signal: Option<i64>,
}

console_event_object!(
    ConsoleTerminateEvent,
    "Symfony\\Component\\Console\\Event\\ConsoleTerminateEvent"
);

impl ConsoleTerminateEvent {
    /// `new ConsoleTerminateEvent($command, $input, $output, $exitCode,
    /// $interruptingSignal)`: `base` holds the command.
    pub fn new(base: ConsoleEvent, exit_code: i64, interrupting_signal: Option<i64>) -> Self {
        Self {
            base,
            exit_code,
            interrupting_signal,
        }
    }

    /// `setExitCode($exitCode)`.
    pub fn set_exit_code(&mut self, exit_code: i64) {
        self.exit_code = exit_code;
    }

    /// `getExitCode()`.
    pub fn get_exit_code(&self) -> i64 {
        self.exit_code
    }

    /// `getInterruptingSignal()`.
    pub fn get_interrupting_signal(&self) -> Option<i64> {
        self.interrupting_signal
    }

    pub fn into_inner(self) -> ConsoleEvent {
        self.base
    }
}
