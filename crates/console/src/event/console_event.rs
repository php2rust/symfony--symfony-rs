//! Port of Symfony\Component\Console\Event\ConsoleEvent.php: the command,
//! input and output an event carries.
//!
//! The event owns the input while it is dispatched, and an
//! [`EventOutput`] in place of the output (see that module): the
//! application takes them back after the dispatch.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Event/ConsoleEvent.php

use symfony_event_dispatcher_contracts::Event;

use super::event_output::EventOutput;
use crate::application::SharedCommand;
use crate::input::input::Input;
use crate::output::output::OutputInterface;

/// `ConsoleEvent`.
pub struct ConsoleEvent {
    pub(crate) event: Event,
    command: Option<SharedCommand>,
    input: Input,
    output: EventOutput,
}

impl ConsoleEvent {
    /// `new ConsoleEvent($command, $input, $output)`.
    pub fn new(command: Option<SharedCommand>, input: Input, output: EventOutput) -> Self {
        Self {
            event: Event::new(),
            command,
            input,
            output,
        }
    }

    /// `getCommand()`.
    pub fn get_command(&self) -> Option<&SharedCommand> {
        self.command.as_ref()
    }

    /// `getInput()`.
    pub fn get_input(&mut self) -> &mut Input {
        &mut self.input
    }

    /// `getInput()`, read only.
    pub fn input(&self) -> &Input {
        &self.input
    }

    /// `getOutput()`.
    pub fn get_output(&mut self) -> &mut dyn OutputInterface {
        &mut self.output
    }

    /// `getOutput()`, read only.
    pub fn output(&self) -> &EventOutput {
        &self.output
    }

    /// The caller's output itself, when the event was made with
    /// [`EventOutput::shared`]: a listener may keep it.
    pub fn shared_output(&self) -> Option<crate::output::shared_output::SharedOutputRef> {
        self.output.shared_output()
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.event.stop_propagation();
    }

    /// What listeners wrote so far, for the application.
    pub(crate) fn take_output(&mut self) -> EventOutput {
        self.output.take()
    }

    /// The input and what listeners wrote, for the application.
    pub fn into_parts(self) -> (Input, EventOutput) {
        (self.input, self.output)
    }
}

/// `EventObject` for an event that wraps a `ConsoleEvent`.
macro_rules! console_event_object {
    ($type:ty, $class:literal) => {
        impl $type {
            pub const CLASS: &'static str = $class;
        }

        impl symfony_event_dispatcher_contracts::EventObject for $type {
            fn class(&self) -> &'static str {
                Self::CLASS
            }

            fn is_propagation_stopped(&self) -> bool {
                self.base.event.is_propagation_stopped()
            }
        }

        impl std::ops::Deref for $type {
            type Target = $crate::event::console_event::ConsoleEvent;

            fn deref(&self) -> &Self::Target {
                &self.base
            }
        }

        impl std::ops::DerefMut for $type {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.base
            }
        }
    };
}
pub(crate) use console_event_object;
