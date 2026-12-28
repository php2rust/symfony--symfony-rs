//! Port of the PHP fixture classes of Symfony\Component\ErrorHandler\Tests
//! that the Rust tests use.
//!
//! Upstream: symfony/error-handler Tests/Fixtures/LoggerThatSetAnErrorHandler.php Tests/Fixtures/ErrorHandlerThatUsesThePreviousOne.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_rustfony_error_handler::BufferingLogger;
use php2rs_rustfony_error_handler::buffering_logger::Record;
use php2rs_rustfony_error_handler::engine::{self, E_ALL, ErrorCallable};
use psr_log::{Context, LogLevel, LoggerInterface};

/// `LoggerThatSetAnErrorHandler`: a `BufferingLogger` that sets the error
/// handler `'is_string'` while it logs.
#[derive(Default)]
pub struct LoggerThatSetAnErrorHandler {
    parent: BufferingLogger,
}

impl LoggerThatSetAnErrorHandler {
    pub fn clean_logs(&self) -> Vec<Record> {
        self.parent.clean_logs()
    }
}

impl LoggerInterface for LoggerThatSetAnErrorHandler {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        engine::set_error_handler(Some(ErrorCallable::function("is_string")), E_ALL);
        self.parent.log(level, message, context);
        engine::restore_error_handler();
    }
}

/// `ErrorHandlerThatUsesThePreviousOne`: its `handleError()` calls the
/// handler it replaced.
pub struct ErrorHandlerThatUsesThePreviousOne {
    previous: Mutex<Option<ErrorCallable>>,
}

impl ErrorHandlerThatUsesThePreviousOne {
    /// `register()`: the `[$handler, 'handleError']` callable it set.
    pub fn register() -> ErrorCallable {
        let handler = Arc::new(Self {
            previous: Mutex::new(None),
        });
        let object = Arc::clone(&handler);
        let callable = ErrorCallable::method(
            &handler,
            "handleError",
            Arc::new(move |r#type, message: &[u8], file: &[u8], line| {
                let previous = object
                    .previous
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                previous.map_or(Ok(false), |previous| {
                    (previous.call())(r#type, message, file, line)
                })
            }),
        );
        let previous = engine::set_error_handler(Some(callable.clone()), E_ALL);
        *handler
            .previous
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = previous;
        callable
    }
}
