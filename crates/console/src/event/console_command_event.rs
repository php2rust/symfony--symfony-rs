//! Port of Symfony\Component\Console\Event\ConsoleCommandEvent.php: the
//! event before a command runs; a listener can disable the command.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Event/ConsoleCommandEvent.php

use super::console_event::{ConsoleEvent, console_event_object};

/// `ConsoleCommandEvent::RETURN_CODE_DISABLED`: the return code for
/// skipped commands, this will also be passed into the terminate event.
pub const RETURN_CODE_DISABLED: i64 = 113;

/// `ConsoleCommandEvent`.
pub struct ConsoleCommandEvent {
    base: ConsoleEvent,
    command_should_run: bool,
}

console_event_object!(
    ConsoleCommandEvent,
    "Symfony\\Component\\Console\\Event\\ConsoleCommandEvent"
);

impl ConsoleCommandEvent {
    pub fn new(base: ConsoleEvent) -> Self {
        Self {
            base,
            command_should_run: true,
        }
    }

    /// `disableCommand()`: the command won't be run.
    pub fn disable_command(&mut self) -> bool {
        self.command_should_run = false;
        false
    }

    /// `enableCommand()`.
    pub fn enable_command(&mut self) -> bool {
        self.command_should_run = true;
        true
    }

    /// `commandShouldRun()`.
    pub fn command_should_run(&self) -> bool {
        self.command_should_run
    }

    pub fn into_inner(self) -> ConsoleEvent {
        self.base
    }
}
