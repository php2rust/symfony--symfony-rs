//! Port of Symfony\Bridge\Monolog\Processor\DebugProcessor.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Processor/DebugProcessor.php
//!
//! The records are kept by request (`spl_object_id($request)` upstream),
//! here by the request's handle; `''` is `None`.

use std::sync::{Mutex, MutexGuard, PoisonError};

use monolog::processor::ProcessorInterface;
use monolog::{Level, LogRecord, ResettableInterface};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::log::DebugLoggerInterface;

/// The records and error counts, by request, in first-seen order.
#[derive(Debug, Default)]
struct Records {
    records: Vec<(Option<RequestHandle>, Vec<PhpArray>)>,
    error_count: Vec<(Option<RequestHandle>, i64)>,
}

fn same_request(a: Option<&RequestHandle>, b: Option<&RequestHandle>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same(b),
        _ => false,
    }
}

/// `DebugProcessor`.
#[derive(Debug, Default)]
pub struct DebugProcessor {
    request_stack: Option<RequestStack>,
    state: Mutex<Records>,
}

impl DebugProcessor {
    /// `new DebugProcessor($requestStack)`.
    pub fn new(request_stack: Option<RequestStack>) -> Self {
        Self {
            request_stack,
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, Records> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `__invoke($record)`.
    pub fn invoke(&self, record: LogRecord) -> LogRecord {
        let key = self
            .request_stack
            .as_ref()
            .and_then(RequestStack::get_current_request);

        let mut entry = PhpArray::new();
        entry.insert(
            "timestamp",
            Value::Int(record.datetime.date().get_timestamp()),
        );
        entry.insert(
            "timestamp_rfc3339",
            Value::from(record.datetime.format("Y-m-d\\TH:i:s.vP")),
        );
        entry.insert("message", Value::from(record.message.clone()));
        entry.insert("priority", Value::Int(record.level.value()));
        entry.insert("priorityName", Value::from(record.level.get_name()));
        entry.insert("context", Value::Array(record.context.clone()));
        entry.insert("channel", Value::from(record.channel.clone()));

        let mut state = self.state();
        match state
            .records
            .iter_mut()
            .find(|(r, _)| same_request(r.as_ref(), key.as_ref()))
        {
            Some((_, records)) => records.push(entry),
            None => state.records.push((key.clone(), vec![entry])),
        }

        let is_error = record.level.is_higher_than(Level::Warning);
        match state
            .error_count
            .iter_mut()
            .find(|(r, _)| same_request(r.as_ref(), key.as_ref()))
        {
            Some((_, count)) => *count += i64::from(is_error),
            None => state.error_count.push((key, i64::from(is_error))),
        }

        record
    }

    /// `getLogs($request)`.
    pub fn get_logs(&self, request: Option<&RequestHandle>) -> Vec<PhpArray> {
        let state = self.state();
        match request {
            Some(request) => state
                .records
                .iter()
                .find(|(r, _)| same_request(r.as_ref(), Some(request)))
                .map_or_default(|(_, records)| records.clone()),
            None => state
                .records
                .iter()
                .flat_map(|(_, records)| records.iter().cloned())
                .collect(),
        }
    }

    /// `countErrors($request)`.
    pub fn count_errors(&self, request: Option<&RequestHandle>) -> i64 {
        let state = self.state();
        match request {
            Some(request) => state
                .error_count
                .iter()
                .find(|(r, _)| same_request(r.as_ref(), Some(request)))
                .map_or(0, |(_, count)| *count),
            None => state.error_count.iter().map(|(_, count)| count).sum(),
        }
    }

    /// `clear()`.
    pub fn clear(&self) {
        *self.state() = Records::default();
    }
}

impl ProcessorInterface for DebugProcessor {
    fn process(&self, record: LogRecord) -> Result<LogRecord, Thrown> {
        Ok(self.invoke(record))
    }

    fn reset(&self) {
        self.clear();
    }
}

impl ResettableInterface for DebugProcessor {
    fn reset(&self) {
        self.clear();
    }
}

impl DebugLoggerInterface for DebugProcessor {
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
