//! Port of Symfony\Component\Console\EventListener\ErrorListener.php:
//! logs a command's error and its non-zero exit code.
//!
//! The `exception` context entry is the `ConsoleError`. The listener
//! object that a dispatcher calls is symfony-console-dependency-injection's
//! (this crate does not depend on symfony/event-dispatcher).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console EventListener/ErrorListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value as php_value;
use psr_log::{ContextValue, LoggerInterface};

use crate::console_events;
use crate::event::console_error_event::ConsoleErrorEvent;
use crate::event::console_event::ConsoleEvent;
use crate::event::console_terminate_event::ConsoleTerminateEvent;

/// `ErrorListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Console\\EventListener\\ErrorListener";

/// `ErrorListener`.
#[derive(Clone, Default)]
pub struct ErrorListener {
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl std::fmt::Debug for ErrorListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ErrorListener")
            .field("logger", &self.logger.is_some())
            .finish()
    }
}

impl ErrorListener {
    /// `new ErrorListener($logger)`.
    pub fn new(logger: Option<Arc<dyn LoggerInterface>>) -> Self {
        Self { logger }
    }

    /// `onConsoleError($event)`.
    pub fn on_console_error(&self, event: &ConsoleErrorEvent) {
        let Some(logger) = &self.logger else {
            return;
        };

        let error = event.get_error();
        let exception = ContextValue::Exception(Arc::new(error.clone()));
        let message = ContextValue::String(error.message().to_owned());

        let input_string = Self::get_input_string(event);
        if input_string.is_empty() {
            logger.critical(
                "An error occurred while using the console. Message: \"{message}\"",
                vec![
                    ("exception".to_owned(), exception),
                    ("message".to_owned(), message),
                ],
            );

            return;
        }

        logger.critical(
            "Error thrown while running command \"{command}\". Message: \"{message}\"",
            vec![
                ("exception".to_owned(), exception),
                ("command".to_owned(), ContextValue::String(input_string)),
                ("message".to_owned(), message),
            ],
        );
    }

    /// `onConsoleTerminate($event)`.
    pub fn on_console_terminate(&self, event: &ConsoleTerminateEvent) {
        let Some(logger) = &self.logger else {
            return;
        };

        let exit_code = event.get_exit_code();

        if exit_code == 0 {
            return;
        }

        let code = ContextValue::Value(php_value::Value::Int(exit_code));
        let input_string = Self::get_input_string(event);
        if input_string.is_empty() {
            logger.debug(
                "The console exited with code \"{code}\"",
                vec![("code".to_owned(), code)],
            );

            return;
        }

        logger.debug(
            "Command \"{command}\" exited with code \"{code}\"",
            vec![
                ("command".to_owned(), ContextValue::String(input_string)),
                ("code".to_owned(), code),
            ],
        );
    }

    /// `getSubscribedEvents()`: event, method and priority.
    pub fn get_subscribed_events() -> [(&'static str, &'static str, i64); 2] {
        [
            (console_events::ERROR, "onConsoleError", -128),
            (console_events::TERMINATE, "onConsoleTerminate", -128),
        ]
    }

    /// `getInputString($event)`.
    fn get_input_string(event: &ConsoleEvent) -> String {
        let command_name = event
            .get_command()
            .and_then(crate::application::SharedCommand::name);
        let input_string = event.input().to_php_string();

        match command_name {
            Some(name) if !name.is_empty() && name != "0" => input_string
                .replace(&format!("'{name}'"), &name)
                .replace(&format!("\"{name}\""), &name),
            _ => input_string,
        }
    }
}
