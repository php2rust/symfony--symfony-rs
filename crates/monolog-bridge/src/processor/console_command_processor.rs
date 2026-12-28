//! Port of Symfony\Bridge\Monolog\Processor\ConsoleCommandProcessor.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Processor/ConsoleCommandProcessor.php

use std::sync::{Mutex, MutexGuard, PoisonError};

use monolog::processor::ProcessorInterface;
use monolog::{LogRecord, ResettableInterface};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_console::console_events;
use symfony_console::event::console_command_event::ConsoleCommandEvent;
use symfony_console::event::console_event::ConsoleEvent;
use symfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, SubscribedMethod,
    Subscription, UndefinedMethod,
};

use super::listener_type_error;
use crate::handler::console_handler;

/// `Symfony\Bridge\Monolog\Processor\ConsoleCommandProcessor`.
pub const CLASS: &str = "Symfony\\Bridge\\Monolog\\Processor\\ConsoleCommandProcessor";

/// `ConsoleCommandProcessor`.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the two upstream constructor flags"
)]
pub struct ConsoleCommandProcessor {
    include_arguments: bool,
    include_options: bool,
    command_data_stack: Mutex<Vec<PhpArray>>,
}

impl Default for ConsoleCommandProcessor {
    fn default() -> Self {
        Self::new(true, false)
    }
}

impl ConsoleCommandProcessor {
    /// `new ConsoleCommandProcessor($includeArguments, $includeOptions)`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream constructor signature"
    )]
    pub fn new(include_arguments: bool, include_options: bool) -> Self {
        Self {
            include_arguments,
            include_options,
            command_data_stack: Mutex::default(),
        }
    }

    fn stack(&self) -> MutexGuard<'_, Vec<PhpArray>> {
        self.command_data_stack
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `__invoke($record)`.
    pub fn invoke(&self, mut record: LogRecord) -> LogRecord {
        let stack = self.stack();
        let isset = record
            .extra
            .get(&Key::from("command"))
            .is_some_and(|v| !v.is_null());
        if let Some(last) = stack.last()
            && !isset
        {
            record.extra.insert("command", Value::Array(last.clone()));
        }
        record
    }

    /// `reset()`: the command data is set on `ConsoleEvents::COMMAND` and
    /// removed on `ConsoleEvents::TERMINATE`; it must outlive any reset
    /// happening while a command is still running.
    #[expect(clippy::unused_self, reason = "upstream's method does nothing")]
    pub const fn reset(&self) {}

    /// `addCommandData($event)`.
    pub fn add_command_data(&self, event: &ConsoleEvent) {
        let mut command_data = PhpArray::new();
        command_data.insert(
            "name",
            event
                .get_command()
                .and_then(symfony_console::application::SharedCommand::name)
                .map_or(Value::Null, Value::from),
        );
        if self.include_arguments {
            command_data.insert("arguments", Value::Array(event.input().get_arguments()));
        }
        if self.include_options {
            command_data.insert("options", Value::Array(event.input().get_options()));
        }
        self.stack().push(command_data);
    }

    /// `removeCommandData()`.
    pub fn remove_command_data(&self) {
        self.stack().pop();
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                console_events::COMMAND,
                Subscription::Prioritized("addCommandData", 1),
            ),
            // records logged on ConsoleEvents::TERMINATE must still carry the command information
            (
                console_events::TERMINATE,
                Subscription::Keyed(SubscribedMethod {
                    method: "removeCommandData",
                    priority: Some(-2048),
                    after: vec![console_handler::CLASS],
                    ..SubscribedMethod::default()
                }),
            ),
        ]
    }
}

/// The `ConsoleEvent` an event object is or extends.
pub(crate) fn console_event(event: &dyn EventObject) -> Option<&ConsoleEvent> {
    if let Some(event) = event.downcast_ref::<ConsoleCommandEvent>() {
        return Some(&**event);
    }
    event
        .downcast_ref::<ConsoleTerminateEvent>()
        .map(|event| &**event)
}

impl ProcessorInterface for ConsoleCommandProcessor {
    fn process(&self, record: LogRecord) -> Result<LogRecord, Thrown> {
        Ok(self.invoke(record))
    }

    fn reset(&self) {
        Self::reset(self);
    }
}

impl ResettableInterface for ConsoleCommandProcessor {
    fn reset(&self) {
        Self::reset(self);
    }
}

impl Callable for ConsoleCommandProcessor {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "addCommandData" => {
                let event = console_event(event).ok_or_else(|| {
                    listener_type_error(
                        CLASS,
                        method,
                        "Symfony\\Component\\Console\\Event\\ConsoleEvent",
                    )
                })?;
                self.add_command_data(event);
                Ok(())
            }
            "removeCommandData" => {
                self.remove_command_data();
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for ConsoleCommandProcessor {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
