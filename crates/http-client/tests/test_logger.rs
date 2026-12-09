//! Port of Symfony\Component\HttpClient\Tests\TestLogger.php: a logger
//! that keeps each message with its `{placeholders}` replaced.
//!
//! Upstream: symfony/http-client Tests/TestLogger.php

use std::sync::{Mutex, PoisonError};

use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};

/// `TestLogger`; `context` keeps the last context, as the anonymous
/// subclass of `testRetryWithDelay()` does.
#[derive(Default)]
pub struct TestLogger {
    pub logs: Mutex<Vec<String>>,
    pub context: Mutex<Context>,
}

fn text(value: &ContextValue) -> String {
    match value {
        ContextValue::String(s) => s.clone(),
        ContextValue::Exception(e) => e.to_string(),
        ContextValue::Value(v) => v
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string()),
    }
}

/// `preg_replace_callback('!\{([^\}\s]++)\}!', ...)`.
fn interpolate(message: &str, context: &Context) -> String {
    let mut out = String::new();
    let mut rest = message;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let name_len = after
            .find(|c: char| '}' == c || c.is_whitespace())
            .unwrap_or(after.len());
        if 0 < name_len && after[name_len..].starts_with('}') {
            let name = &after[..name_len];
            match context.iter().find(|(k, _)| k == name) {
                Some((_, value)) => out.push_str(&text(value)),
                None => out.push_str(&rest[start..start + name_len + 2]),
            }
            rest = &after[name_len + 1..];
        } else {
            out.push('{');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

impl LoggerInterface for TestLogger {
    fn log(&self, _level: LogLevel, message: &str, context: Context) {
        self.logs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(interpolate(message, &context));
        *self.context.lock().unwrap_or_else(PoisonError::into_inner) = context;
    }
}
