//! Port of Symfony\Component\HttpKernel\Log\Logger.php: a minimalist
//! PSR-3 logger that writes to a file, a stream or PHP's error log.
//!
//! The level is a `psr_log::LogLevel`, so a log call cannot name an
//! invalid level; the minimal level is a string, as upstream's. PHP's
//! `error_log()` (no output) writes the line to the standard error, as
//! the CLI SAPI does without an `error_log` ini setting (there is no
//! ini here). The output is a path (`fopen($output, 'a')`) or a writer
//! (a stream resource). A message is a string (PHP casts a
//! `\Stringable` message). In the context, an exception (the
//! `exception` entry) is `[object <class>]`, the class of a `Thrown` or
//! `Exception`. Logs are recorded (debug mode with a request stack) by
//! request handle; `getLogs()` and `countErrors()` take a request
//! handle.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Log/Logger.php

use std::fmt;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};

/// `DateTimeInterface::RFC3339`.
const RFC3339: &str = "Y-m-d\\TH:i:sP";
/// `DATE_RFC3339_EXTENDED`.
const RFC3339_EXTENDED: &str = "Y-m-d\\TH:i:s.vP";

/// `self::LEVELS`: the index of a level, from `debug`.
const fn level_index(level: LogLevel) -> usize {
    match level {
        LogLevel::Debug => 0,
        LogLevel::Info => 1,
        LogLevel::Notice => 2,
        LogLevel::Warning => 3,
        LogLevel::Error => 4,
        LogLevel::Critical => 5,
        LogLevel::Alert => 6,
        LogLevel::Emergency => 7,
    }
}

/// `self::PRIORITIES`.
const fn priority(level: LogLevel) -> i64 {
    match level {
        LogLevel::Debug => 100,
        LogLevel::Info => 200,
        LogLevel::Notice => 250,
        LogLevel::Warning => 300,
        LogLevel::Error => 400,
        LogLevel::Critical => 500,
        LogLevel::Alert => 550,
        LogLevel::Emergency => 600,
    }
}

/// The level named `name` (`isset(self::LEVELS[$name])`).
pub fn level_of(name: &str) -> Option<LogLevel> {
    symfony_dependency_injection::logger_object::level_of(name)
}

/// `$formatter($level, $message, $context)`.
pub type Formatter = dyn Fn(LogLevel, &str, &Context) -> String + Send + Sync;

/// Where the lines go: `$this->handle`, or `error_log()` without one.
pub enum Output {
    /// No output: PHP's error log (the standard error here).
    ErrorLog,
    /// A path, opened for appending.
    Path(String),
    /// A stream resource.
    Writer(Box<dyn Write + Send>),
}

/// `InvalidArgumentException` (`Psr\Log\InvalidArgumentException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidArgumentException(pub String);

impl fmt::Display for InvalidArgumentException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InvalidArgumentException {}

#[derive(Default)]
struct Records {
    /// `$this->logs`, by request (`spl_object_id($request)`, `''` for
    /// none), in the order of their first record.
    logs: Vec<(Option<RequestHandle>, Vec<PhpArray>)>,
    /// `$this->errorCount`, by request.
    error_count: Vec<(Option<RequestHandle>, i64)>,
}

fn same_request(a: Option<&RequestHandle>, b: Option<&RequestHandle>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same(b),
        _ => false,
    }
}

/// `Logger`.
pub struct Logger {
    min_level_index: usize,
    formatter: Option<Arc<Formatter>>,
    debug: Mutex<bool>,
    handle: Option<Mutex<Box<dyn Write + Send>>>,
    request_stack: Option<RequestStack>,
    records: Mutex<Records>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl fmt::Debug for Logger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Logger")
            .field("min_level_index", &self.min_level_index)
            .finish_non_exhaustive()
    }
}

impl Logger {
    /// `new Logger($minLevel, $output, $formatter, $requestStack,
    /// $debug)`. `shell_verbosity` is `(int) ($_ENV['SHELL_VERBOSITY'] ??
    /// $_SERVER['SHELL_VERBOSITY'] ?? 0)`, for a `null` minimal level.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a level that does not
    /// exist or an output that cannot be opened.
    pub fn new(
        min_level: Option<&str>,
        output: Output,
        formatter: Option<Arc<Formatter>>,
        request_stack: Option<RequestStack>,
        debug: bool,
        shell_verbosity: i64,
    ) -> Result<Self, InvalidArgumentException> {
        let is_std_stream = match &output {
            Output::ErrorLog => true,
            Output::Path(path) => path == "php://stdout" || path == "php://stderr",
            Output::Writer(_) => false,
        };
        let min_level = min_level.map_or_else(
            || {
                match shell_verbosity {
                    -1 => LogLevel::Error,
                    1 => LogLevel::Notice,
                    2 => LogLevel::Info,
                    3 => LogLevel::Debug,
                    _ if is_std_stream => LogLevel::Error,
                    _ => LogLevel::Warning,
                }
                .as_str()
                .to_owned()
            },
            ToOwned::to_owned,
        );

        let Some(min_level) = level_of(&min_level) else {
            return Err(InvalidArgumentException(format!(
                "The log level \"{min_level}\" does not exist."
            )));
        };

        let handle: Option<Box<dyn Write + Send>> =
            match output {
                Output::ErrorLog => None,
                Output::Path(path) if path.is_empty() || path == "0" => None,
                Output::Path(path) => Some(open(&path).ok_or_else(|| {
                    InvalidArgumentException(format!("Unable to open \"{path}\"."))
                })?),
                Output::Writer(writer) => Some(writer),
            };

        Ok(Self {
            min_level_index: level_index(min_level),
            formatter,
            debug: Mutex::new(debug),
            handle: handle.map(Mutex::new),
            request_stack,
            records: Mutex::new(Records::default()),
        })
    }

    /// `enableDebug()`.
    pub fn enable_debug(&self) {
        *lock(&self.debug) = true;
    }

    /// `log($level, $message, $context)` with the level's name.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a level that does not
    /// exist.
    pub fn log_named(
        &self,
        level: &str,
        message: &str,
        context: Context,
    ) -> Result<(), InvalidArgumentException> {
        let Some(level) = level_of(level) else {
            return Err(InvalidArgumentException(format!(
                "The log level \"{level}\" does not exist."
            )));
        };
        self.write(level, message, context);
        Ok(())
    }

    fn write(&self, level: LogLevel, message: &str, context: Context) {
        if level_index(level) < self.min_level_index {
            return;
        }

        let line = match &self.formatter {
            Some(formatter) => formatter(level, message, &context),
            None => format(level, message, &context, self.handle.is_some()),
        };
        if let Some(handle) = &self.handle {
            // `@fwrite()`: a failed write is ignored.
            let _ = writeln!(lock(handle), "{line}");
        } else {
            error_log(&line);
        }

        if *lock(&self.debug)
            && let Some(request_stack) = &self.request_stack
        {
            self.record(request_stack, level, message, context);
        }
    }

    /// `getLogs($request)`: a request's records, or all of them.
    pub fn get_logs(&self, request: Option<&RequestHandle>) -> Vec<PhpArray> {
        let records = lock(&self.records);
        match request {
            Some(request) => records
                .logs
                .iter()
                .find(|(r, _)| same_request(r.as_ref(), Some(request)))
                .map_or_else(Vec::new, |(_, logs)| logs.clone()),
            None => records
                .logs
                .iter()
                .flat_map(|(_, logs)| logs.iter().cloned())
                .collect(),
        }
    }

    /// `countErrors($request)`: a request's errors, or all of them.
    pub fn count_errors(&self, request: Option<&RequestHandle>) -> i64 {
        let records = lock(&self.records);
        match request {
            Some(request) => records
                .error_count
                .iter()
                .find(|(r, _)| same_request(r.as_ref(), Some(request)))
                .map_or(0, |(_, count)| *count),
            None => records.error_count.iter().map(|(_, count)| count).sum(),
        }
    }

    /// `clear()`.
    pub fn clear(&self) {
        let mut records = lock(&self.records);
        records.logs.clear();
        records.error_count.clear();
    }

    /// `record($level, $message, $context)`.
    fn record(
        &self,
        request_stack: &RequestStack,
        level: LogLevel,
        message: &str,
        context: Context,
    ) {
        let request = request_stack.get_current_request();
        let now = DateTimeImmutable::now();
        let mut context_array = PhpArray::new();
        for (key, value) in context {
            context_array.insert(key.as_str(), context_value(&value));
        }
        let entry = php_array![
            "channel" => Value::Null,
            "context" => context_array,
            "message" => message,
            "priority" => priority(level),
            "priorityName" => level.as_str(),
            "timestamp" => now.format("U").parse::<i64>().unwrap_or(0),
            "timestamp_rfc3339" => now.format(RFC3339_EXTENDED),
        ];

        let mut records = lock(&self.records);
        match records
            .logs
            .iter_mut()
            .find(|(r, _)| same_request(r.as_ref(), request.as_ref()))
        {
            Some((_, logs)) => logs.push(entry),
            None => records.logs.push((request.clone(), vec![entry])),
        }
        let is_error = matches!(
            level,
            LogLevel::Error | LogLevel::Critical | LogLevel::Alert | LogLevel::Emergency
        );
        match records
            .error_count
            .iter_mut()
            .find(|(r, _)| same_request(r.as_ref(), request.as_ref()))
        {
            Some((_, count)) => *count += i64::from(is_error),
            None => records.error_count.push((request, i64::from(is_error))),
        }
    }
}

impl LoggerInterface for Logger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.write(level, message, context);
    }
}

/// `fopen($output, 'a')` for the streams and files a path names.
fn open(path: &str) -> Option<Box<dyn Write + Send>> {
    match path {
        "php://stdout" | "php://output" => Some(Box::new(std::io::stdout())),
        "php://stderr" => Some(Box::new(std::io::stderr())),
        "php://memory" | "php://temp" => Some(Box::new(std::io::sink())),
        path => OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .ok()
            .map(|file| Box::new(file) as Box<dyn Write + Send>),
    }
}

/// `error_log($message)` under the CLI SAPI without an `error_log` ini
/// setting: the message and a newline on the standard error.
fn error_log(message: &str) {
    let _ = writeln!(std::io::stderr(), "{message}");
}

/// A context value as a PHP value, for the records.
fn context_value(value: &ContextValue) -> Value {
    match value {
        ContextValue::String(s) => Value::from(s.as_str()),
        ContextValue::Value(v) => v.clone(),
        ContextValue::Exception(e) => {
            let error: &(dyn std::error::Error + 'static) = &**e;
            match error.downcast_ref::<Thrown>() {
                Some(thrown) => Value::from(thrown.message.clone()),
                None => Value::from(e.to_string()),
            }
        }
    }
}

/// `format($level, $message, $context, $prefixDate)`.
pub fn format(level: LogLevel, message: &str, context: &Context, prefix_date: bool) -> String {
    let mut message = message.to_owned();
    if message.contains('{') {
        let replacements: Vec<(String, String)> = context
            .iter()
            .map(|(key, value)| (format!("{{{key}}}"), replacement(value)))
            .collect();
        message = strtr(&message, &replacements);
    }

    let log = format!("[{}] {message}", level.as_str());
    if prefix_date {
        return format!("{} {log}", DateTimeImmutable::now().format(RFC3339));
    }
    log
}

/// The text a context value replaces its placeholder with.
fn replacement(value: &ContextValue) -> String {
    match value {
        ContextValue::String(s) => s.clone(),
        ContextValue::Exception(e) => {
            let error: &(dyn std::error::Error + 'static) = &**e;
            let class = error
                .downcast_ref::<Thrown>()
                .map_or_else(|| "Exception".to_owned(), |thrown| thrown.class.clone());
            format!("[object {class}]")
        }
        ContextValue::Value(value) => {
            if let Some(string) = value.to_php_string_or_stringable()
                && !matches!(value, Value::Resource(_))
            {
                return string.to_string_lossy().into_owned();
            }
            if let Some(date) = php2rs_compatibility_tools::date::object::date_of(value) {
                return date.format(RFC3339);
            }
            match value {
                Value::Object(object) => format!("[object {}]", object.class()),
                Value::Array(_) => "[array]".to_owned(),
                _ => "[resource]".to_owned(),
            }
        }
    }
}

/// `strtr($string, $replacements)`: at each position, the longest key
/// that matches is replaced; replaced text is not searched again.
fn strtr(string: &str, replacements: &[(String, String)]) -> String {
    let mut out = String::with_capacity(string.len());
    let mut rest = string;
    while !rest.is_empty() {
        let found = replacements
            .iter()
            .filter(|(key, _)| !key.is_empty() && rest.starts_with(key.as_str()))
            .max_by_key(|(key, _)| key.len());
        if let Some((key, value)) = found {
            out.push_str(value);
            rest = &rest[key.len()..];
        } else {
            let mut chars = rest.chars();
            if let Some(c) = chars.next() {
                out.push(c);
            }
            rest = chars.as_str();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strtr_takes_the_longest_key() {
        let replacements = [
            ("{a}".to_owned(), "1".to_owned()),
            ("{a}b".to_owned(), "2".to_owned()),
        ];
        assert_eq!("2 1", strtr("{a}b {a}", &replacements));
    }

    #[test]
    fn php_string_of_values() {
        assert_eq!("", replacement(&ContextValue::Value(Value::Null)));
        assert_eq!("1", replacement(&ContextValue::Value(Value::Bool(true))));
        assert_eq!(
            "[array]",
            replacement(&ContextValue::Value(Value::Array(PhpArray::new())))
        );
        assert_eq!("0.5", replacement(&ContextValue::Value(Value::Float(0.5))));
    }
}
