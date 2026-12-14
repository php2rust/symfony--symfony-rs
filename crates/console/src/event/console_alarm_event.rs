//! Port of Symfony\Component\Console\Event\ConsoleAlarmEvent.php: the
//! event when the application receives `SIGALRM`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Event/ConsoleAlarmEvent.php

use super::console_event::{ConsoleEvent, console_event_object};
use super::console_signal_event::checked_exit_code;
use crate::exception::Result;

/// `ConsoleAlarmEvent`.
pub struct ConsoleAlarmEvent {
    base: ConsoleEvent,
    exit_code: Option<i64>,
}

console_event_object!(
    ConsoleAlarmEvent,
    "Symfony\\Component\\Console\\Event\\ConsoleAlarmEvent"
);

impl ConsoleAlarmEvent {
    /// `new ConsoleAlarmEvent($command, $input, $output, $exitCode)`:
    /// `base` holds the command; `None` is `false`.
    pub fn new(base: ConsoleEvent, exit_code: Option<i64>) -> Self {
        Self { base, exit_code }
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
