//! Port of Symfony\Component\HttpKernel\Log\DebugLoggerInterface.php.
//!
//! Upstream: symfony/http-kernel Log/DebugLoggerInterface.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_http_foundation::request_stack::RequestHandle;

use super::Logger;

/// `DebugLoggerInterface`: a logger that keeps its records.
pub trait DebugLoggerInterface: Send + Sync {
    /// `getLogs($request)`: the records of a request, or all of them. A
    /// record has `timestamp`, `message`, `priority`, `priorityName`,
    /// `context`, `channel`, and may have `scream` and `errorCount`.
    fn get_logs(&self, request: Option<&RequestHandle>) -> Vec<PhpArray>;

    /// `countErrors($request)`.
    fn count_errors(&self, request: Option<&RequestHandle>) -> i64;

    /// `clear()`.
    fn clear(&self);
}

impl DebugLoggerInterface for Logger {
    fn get_logs(&self, request: Option<&RequestHandle>) -> Vec<PhpArray> {
        Self::get_logs(self, request)
    }

    fn count_errors(&self, request: Option<&RequestHandle>) -> i64 {
        Self::count_errors(self, request)
    }

    fn clear(&self) {
        Self::clear(self);
    }
}
