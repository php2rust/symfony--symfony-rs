//! Port of the bridge's Tests/TestLogger.php: a logger that keeps its
//! records.
//!
//! Upstream: symfony/fake-chat-notifier Tests/TestLogger.php

use std::sync::Mutex;

use psr_log::{Context, LogLevel, LoggerInterface};

/// One entry of `$logs`.
#[derive(Debug)]
pub struct Log {
    pub level: LogLevel,
    pub message: String,
}

/// `final class TestLogger extends AbstractLogger`.
#[derive(Debug, Default)]
pub struct TestLogger {
    pub logs: Mutex<Vec<Log>>,
}

impl LoggerInterface for TestLogger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        self.logs.lock().unwrap().push(Log {
            level,
            message: message.to_owned(),
        });
    }
}
