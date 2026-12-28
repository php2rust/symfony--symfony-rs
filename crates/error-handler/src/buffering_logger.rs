//! Port of Symfony\Component\ErrorHandler\BufferingLogger.php: a logger
//! that keeps its records until they are taken with `cleanLogs()`; the
//! records still held when it is dropped go to `error_log()`, dated, with
//! their `{placeholders}` replaced.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler BufferingLogger.php

use std::sync::{Mutex, PoisonError};

use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};

/// A record: `[$level, $message, $context]`.
pub type Record = (LogLevel, String, Context);

/// `BufferingLogger`.
#[derive(Default)]
pub struct BufferingLogger {
    logs: Mutex<Vec<Record>>,
}

impl BufferingLogger {
    pub fn new() -> Self {
        Self::default()
    }

    /// `cleanLogs()`: the records, which the logger no longer holds.
    pub fn clean_logs(&self) -> Vec<Record> {
        std::mem::take(&mut *self.logs.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl LoggerInterface for BufferingLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.logs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((level, message.to_owned(), context));
    }
}

impl Drop for BufferingLogger {
    fn drop(&mut self) {
        let logs = std::mem::take(self.logs.get_mut().unwrap_or_else(PoisonError::into_inner));
        for (level, mut message, context) in logs {
            if message.contains('{') {
                for (key, value) in &context {
                    let text = match value {
                        ContextValue::String(s) => s.clone(),
                        ContextValue::Exception(e) => format!("[object {}]", exception_class(e)),
                        ContextValue::Value(v) => value_text(v),
                    };
                    message = message.replace(&format!("{{{key}}}"), &text);
                }
            }
            let date =
                php2rs_compatibility_tools::date::DateTimeImmutable::now().format("Y-m-d\\TH:i:sP");
            crate::engine::error_log(format!("{date} [{level}] {message}").as_bytes(), 0);
        }
    }
}

/// `get_debug_type()` of a logged exception.
fn exception_class(e: &(dyn std::error::Error + Send + Sync + 'static)) -> String {
    if let Some(thrown) = e.downcast_ref::<php2rs_compatibility_tools::value::Thrown>() {
        return thrown.class.clone();
    }
    if e.is::<crate::exception::silenced_error_context::SilencedErrorContext>() {
        return crate::exception::silenced_error_context::CLASS.to_owned();
    }
    "Throwable".to_owned()
}

/// A context value as `__destruct()` puts it in the message: scalars as
/// strings, `[object Class]`, or `[type]`.
fn value_text(value: &php2rs_compatibility_tools::value::Value) -> String {
    use php2rs_compatibility_tools::value::Value;
    match value {
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
            String::from_utf8_lossy(
                php2rs_compatibility_tools::value::ops::to_string(value)
                    .unwrap_or_default()
                    .as_bytes(),
            )
            .into_owned()
        }
        Value::Object(object) => format!("[object {}]", object.class()),
        Value::Array(_) => "[array]".to_owned(),
        Value::Resource(_) => "[resource]".to_owned(),
    }
}
