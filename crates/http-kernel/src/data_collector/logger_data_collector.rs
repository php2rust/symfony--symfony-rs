//! Port of Symfony\Component\HttpKernel\DataCollector\LoggerDataCollector.php.
//!
//! The logger is a [`DebugLoggerInterface`] (`DebugLoggerConfigurator::
//! getDebugLogger()` reads Monolog processors, which are not ported). An
//! exception in a record's context is a PHP object: a
//! `SilencedErrorContext` or an `\ErrorException` (its `getSeverity()`,
//! `getLine()` and `getFile()`, else its properties). The `xxh128` hash
//! that groups deprecations is only a key of a list PHP then drops
//! (`array_values()`): the key here is the hashed text itself.
//!
//! Upstream: symfony/http-kernel DataCollector/LoggerDataCollector.php

use std::any::Any;
use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::{Classes, unserialize};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpString, Value};
use symfony_error_handler::exception::silenced_error_context::{self, SilencedErrorContext};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_var_dumper::caster::caster::Caster;
use symfony_var_dumper::caster::trace_stub;
use symfony_var_dumper::cloner::stub::TraceOptions;
use symfony_var_dumper::{CasterFn, Data, Kind, StubObject, caster};

use super::{DataCollector, DataCollectorInterface, LateDataCollectorInterface};
use crate::exception::Throwable;
use crate::log::DebugLoggerInterface;
use crate::profiler::ProfiledCollector;
use crate::template_getters;

/// `E_DEPRECATED` and `E_USER_DEPRECATED`.
const DEPRECATIONS: [i64; 2] = [8192, 16384];

/// `\DateTimeInterface::RFC3339_EXTENDED`.
const RFC3339_EXTENDED: &str = "Y-m-d\\TH:i:s.vP";

/// `LoggerDataCollector`.
#[derive(Clone)]
pub struct LoggerDataCollector {
    /// `DataCollector`'s `$data`.
    pub base: DataCollector,
    logger: Option<Arc<dyn DebugLoggerInterface>>,
    container_path_prefix: Option<String>,
    request_stack: Option<RequestStack>,
    current_request: Option<RequestHandle>,
    processed_logs: Option<Vec<PhpArray>>,
}

impl std::fmt::Debug for LoggerDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoggerDataCollector")
            .field("data", &self.base.data)
            .field("container_path_prefix", &self.container_path_prefix)
            .finish_non_exhaustive()
    }
}

/// `$object instanceof $class`.
fn is_a(object: &Object, class: &str) -> bool {
    object.class() == class || object.instance_of(class)
}

/// `$exception->$method()`, else the property PHP's method returns.
fn int_of(object: &Object, method: &str, property: &str) -> i64 {
    let value = object
        .call_method(method, &[])
        .and_then(Result::ok)
        .or_else(|| object.properties().get(&Key::from(property)).cloned())
        .unwrap_or_default();
    php2rs_compatibility_tools::value::ops::to_int(&value)
}

fn text_of(object: &Object, method: &str, property: &str) -> PhpString {
    object
        .call_method(method, &[])
        .and_then(Result::ok)
        .or_else(|| object.properties().get(&Key::from(property)).cloned())
        .and_then(|v| v.to_php_string())
        .unwrap_or_default()
}

/// `$log['context']['exception']` when it is an object.
fn exception_of(log: &PhpArray) -> Option<Object> {
    match log.get(&Key::from("context")) {
        Some(Value::Array(context)) => match context.get(&Key::from("exception")) {
            Some(Value::Object(o)) => Some(Arc::clone(o)),
            _ => None,
        },
        _ => None,
    }
}

/// `$exception instanceof SilencedErrorContext`.
fn is_silenced(exception: &Object) -> bool {
    is_a(exception, silenced_error_context::CLASS)
}

/// `$context->count`.
fn silenced_count(exception: &Object) -> i64 {
    exception
        .downcast_ref::<SilencedErrorContext>()
        .map_or_else(
            || {
                exception
                    .properties()
                    .get(&Key::from("count"))
                    .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
            },
            SilencedErrorContext::count,
        )
}

/// `spl_object_id($object)`.
fn object_id(object: &Object) -> usize {
    Arc::as_ptr(object).cast::<()>() as usize
}

/// `isSilencedOrDeprecationErrorLog($log)`.
fn is_silenced_or_deprecation_error_log(log: &PhpArray) -> bool {
    let Some(exception) = exception_of(log) else {
        return false;
    };
    if is_silenced(&exception) {
        return true;
    }
    is_a(&exception, "ErrorException")
        && DEPRECATIONS.contains(&int_of(&exception, "getSeverity", "\0*\0severity"))
}

/// `(new \DateTimeImmutable())->setTimestamp($time)->format($format)`.
fn format_time(time: i64, format: &str) -> Value {
    php2rs_compatibility_tools::date::DateTimeImmutable::new("now", None).map_or(Value::Null, |d| {
        Value::string(d.set_timestamp(time).format(format))
    })
}

/// One of PHP's class names: `[a-zA-Z_\x7f-\xff][a-zA-Z0-9_\x7f-\xff]*`
/// parts, at least two, joined by `\`.
fn is_class_name(name: &[u8]) -> bool {
    let parts: Vec<&[u8]> = name.split(|b| *b == b'\\').collect();
    parts.len() >= 2
        && parts.iter().all(|part| {
            part.first()
                .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_' || *b >= 0x7f)
                && part
                    .iter()
                    .all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b >= 0x7f)
        })
}

/// `file($path, FILE_IGNORE_NEW_LINES)`.
fn file_lines(content: &[u8]) -> Vec<&[u8]> {
    let mut lines: Vec<&[u8]> = content.split(|b| *b == b'\n').collect();
    if content.ends_with(b"\n") {
        lines.pop();
    }
    lines
}

impl LoggerDataCollector {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\DataCollector\\LoggerDataCollector";

    /// `new LoggerDataCollector($logger, $containerPathPrefix,
    /// $requestStack)`.
    pub fn new(
        logger: Option<Arc<dyn DebugLoggerInterface>>,
        container_path_prefix: Option<String>,
        request_stack: Option<RequestStack>,
    ) -> Self {
        Self {
            base: DataCollector::new(),
            logger,
            container_path_prefix,
            request_stack,
            current_request: None,
            processed_logs: None,
        }
    }

    /// The collector `unserialize()` gives from its `__serialize()` data:
    /// without a logger or a request stack.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::new(None, None, None);
        collector.base.unserialize(data);
        collector
    }

    /// `$this->data[$key] ?? null`, from the array or the `Data` of its
    /// clone.
    fn data(&self, key: &str) -> Option<Value> {
        let key = Key::from(key);
        match &self.base.data {
            Value::Array(data) => data.get(&key).cloned(),
            other => Data::from_value(other)
                .filter(|d| d.isset(&key))
                .map(|d| d.get(&key)),
        }
    }

    fn count(&self, key: &str) -> i64 {
        self.data(key)
            .map_or(0, |v| php2rs_compatibility_tools::value::ops::to_int(&v))
    }

    /// `getLogs()`: a `Data` after `lateCollect()`, else `[]`.
    pub fn get_logs(&self) -> Value {
        self.data("logs")
            .unwrap_or_else(|| Value::Array(PhpArray::new()))
    }

    /// `getProcessedLogs()`: each log's type (`error`, `deprecation`,
    /// `silenced` or `regular`), count, time, priority, channel, message
    /// and context, from the oldest.
    pub fn get_processed_logs(&mut self) -> Vec<PhpArray> {
        if let Some(logs) = &self.processed_logs {
            return logs.clone();
        }
        let raw_logs = self.get_logs();
        let Some(raw_logs) = Data::from_value(&raw_logs) else {
            self.processed_logs = Some(Vec::new());
            return Vec::new();
        };

        let mut logs = Vec::new();
        let Value::Array(items) = raw_logs.get_value(false) else {
            return logs;
        };
        for raw_log in items.values() {
            let Some(raw_log) = Data::from_value(raw_log) else {
                continue;
            };
            // $rawLogData = $rawLog->getValue(): each entry a Data
            let raw_log_data = match raw_log.get_value(false) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let entry = |name: &str| {
                raw_log_data
                    .get(&Key::from(name))
                    .cloned()
                    .unwrap_or_default()
            };
            let field = |name: &str| {
                raw_log_data
                    .get(&Key::from(name))
                    .map(|v| Data::from_value(v).map_or_else(|| v.clone(), |d| d.get_value(false)))
            };
            let priority = field("priority").unwrap_or_default();
            let scream = field("scream");
            let log_type = if php2rs_compatibility_tools::value::ops::to_int(&priority) > 300 {
                "error"
            } else if matches!(scream, Some(Value::Bool(false))) {
                "deprecation"
            } else if matches!(scream, Some(Value::Bool(true))) {
                "silenced"
            } else {
                "regular"
            };
            let mut log = PhpArray::new();
            log.insert("type", Value::string(log_type));
            log.insert("errorCount", field("errorCount").unwrap_or(Value::Int(1)));
            log.insert("timestamp", field("timestamp_rfc3339").unwrap_or_default());
            log.insert("priority", priority);
            log.insert("priorityName", field("priorityName").unwrap_or_default());
            log.insert("channel", field("channel").unwrap_or_default());
            log.insert("message", entry("message"));
            log.insert("context", entry("context"));
            logs.push(log);
        }

        // sort logs from oldest to newest
        logs.sort_by(|a, b| {
            let time = |log: &PhpArray| {
                log.get(&Key::from("timestamp"))
                    .cloned()
                    .unwrap_or_default()
            };
            php2rs_compatibility_tools::value::ops::spaceship(&time(a), &time(b)).cmp(&0)
        });

        self.processed_logs = Some(logs.clone());
        logs
    }

    /// `getFilters()`: the channels of the processed logs, and the
    /// priorities by name.
    pub fn get_filters(&mut self) -> PhpArray {
        let mut priorities = PhpArray::new();
        for (name, value) in [
            ("Debug", 100),
            ("Info", 200),
            ("Notice", 250),
            ("Warning", 300),
            ("Error", 400),
            ("Critical", 500),
            ("Alert", 550),
            ("Emergency", 600),
        ] {
            priorities.insert(name, Value::Int(value));
        }

        let mut channels: Vec<PhpString> = Vec::new();
        for log in self.get_processed_logs() {
            let channel = log
                .get(&Key::from("channel"))
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            if channel.as_bytes().trim_ascii().is_empty() || channels.contains(&channel) {
                continue;
            }
            channels.push(channel);
        }
        channels.sort();

        let mut filters = PhpArray::new();
        filters.insert(
            "channel",
            Value::Array(PhpArray::list(channels.into_iter().map(Value::String))),
        );
        filters.insert("priority", Value::Array(priorities));
        filters
    }

    /// `getPriorities()`.
    pub fn get_priorities(&self) -> Value {
        self.data("priorities")
            .unwrap_or_else(|| Value::Array(PhpArray::new()))
    }

    /// `countErrors()`.
    pub fn count_errors(&self) -> i64 {
        self.count("error_count")
    }

    /// `countDeprecations()`.
    pub fn count_deprecations(&self) -> i64 {
        self.count("deprecation_count")
    }

    /// `countWarnings()`.
    pub fn count_warnings(&self) -> i64 {
        self.count("warning_count")
    }

    /// `countScreams()`.
    pub fn count_screams(&self) -> i64 {
        self.count("scream_count")
    }

    /// `getCasters()`: file and line are enough to locate a deprecation;
    /// source excerpts would be costly to extract and to store.
    fn get_casters() -> Vec<(String, CasterFn)> {
        let skip_deprecation_source = || {
            caster(|v, mut a, _stub, _is_nested, _filter| {
                let is_deprecation = match v {
                    Value::Object(e) => {
                        DEPRECATIONS.contains(&int_of(e, "getSeverity", "\0*\0severity"))
                    }
                    _ => false,
                };
                let trace = Key::from_bytes(format!("{}trace", Caster::PREFIX_VIRTUAL).as_bytes());
                if is_deprecation
                    && let Some(stub) = a.get(&trace).and_then(StubObject::from_value)
                    && let Kind::TraceStub(options) = *stub.kind()
                    && let Value::Array(frames) = stub.get().value
                {
                    let options = TraceOptions {
                        src_context: Some(-1),
                        ..options
                    };
                    a.insert(trace, trace_stub::new(frames, options).to_value());
                }
                Ok(a)
            })
        };
        let mut casters = DataCollector::get_casters();
        casters.push(("ErrorException".to_owned(), skip_deprecation_source()));
        casters.push((
            silenced_error_context::CLASS.to_owned(),
            skip_deprecation_source(),
        ));
        casters
    }

    /// `getCompilerLogs()`: the `Compiler.log` lines by compiler pass.
    pub fn get_compiler_logs(&mut self) -> Data {
        let path = self
            .data("compiler_logs_filepath")
            .and_then(|v| v.to_php_string());
        let logs = Self::get_container_compiler_logs(path.as_ref());
        self.base
            .clone_var_with(&Value::Array(logs), Self::get_casters())
    }

    /// `getContainerDeprecationLogs()`: the `Deprecations.log` the
    /// container wrote, as logs.
    fn get_container_deprecation_logs(&self) -> Vec<PhpArray> {
        let Some(prefix) = &self.container_path_prefix else {
            return Vec::new();
        };
        let file = format!("{prefix}Deprecations.log");
        let path = Path::new(&file);
        if !path.is_file() {
            return Vec::new();
        }
        let Ok(content) = std::fs::read(path) else {
            return Vec::new();
        };
        let content = content.trim_ascii();
        if content.is_empty() {
            return Vec::new();
        }

        let boot_time = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|d| i64::try_from(d.as_secs()).ok())
            .unwrap_or(0);
        let Some(Value::Array(entries)) = unserialize(
            content,
            &Classes::new(),
            &php2rs_compatibility_tools::value::constants::Registry::empty(),
        ) else {
            return Vec::new();
        };

        let mut logs = Vec::new();
        for entry in entries.values() {
            let Value::Array(entry) = entry else {
                continue;
            };
            let get = |name: &str| entry.get(&Key::from(name)).cloned().unwrap_or_default();
            let trace = match get("trace") {
                Value::Array(trace) => trace,
                _ => PhpArray::new(),
            };
            let silenced = SilencedErrorContext::new(
                php2rs_compatibility_tools::value::ops::to_int(&get("type")),
                get("file").to_php_string().unwrap_or_default(),
                php2rs_compatibility_tools::value::ops::to_int(&get("line")),
            )
            .with_trace(trace)
            .with_count(php2rs_compatibility_tools::value::ops::to_int(&get(
                "count",
            )));
            let mut log = PhpArray::new();
            for (key, value) in entry.iter() {
                let name = key.bytes();
                if !matches!(
                    name.as_ref(),
                    b"type" | b"file" | b"line" | b"trace" | b"count"
                ) {
                    log.insert(key.clone(), value.clone());
                }
            }
            let mut exception = PhpArray::new();
            exception.insert("exception", Value::new_object(silenced));
            log.insert("context", Value::Array(exception));
            log.insert("timestamp", Value::Int(boot_time));
            log.insert(
                "timestamp_rfc3339",
                format_time(boot_time, RFC3339_EXTENDED),
            );
            log.insert("priority", Value::Int(100));
            log.insert("priorityName", Value::string("DEBUG"));
            log.insert("channel", Value::Null);
            log.insert("scream", Value::Bool(false));
            logs.push(log);
        }
        logs
    }

    /// `getContainerCompilerLogs($compilerLogsFilepath)`.
    fn get_container_compiler_logs(path: Option<&PhpString>) -> PhpArray {
        let mut logs = PhpArray::new();
        let Some(path) = path.filter(|p| !p.as_bytes().is_empty()) else {
            return logs;
        };
        let Some(path) = php2rs_compatibility_tools::value::path::to_path(path.as_bytes())
            .filter(|p| p.is_file())
        else {
            return logs;
        };
        let Ok(content) = std::fs::read(path) else {
            return logs;
        };

        for line in file_lines(&content) {
            let at = line.windows(2).position(|w| w == b": ");
            let (pass, message) = match at {
                Some(at) if is_class_name(&line[..at]) => (&line[..at], &line[at + 2..]),
                _ => (b"Unknown Compiler Pass".as_slice(), line),
            };
            let key = Key::from(PhpString::from(pass));
            let mut entry = PhpArray::new();
            entry.insert("message", Value::String(PhpString::from(message)));
            match logs.get_mut(&key) {
                Some(Value::Array(list)) => {
                    let _ = list.push(Value::Array(entry));
                }
                _ => logs.insert(key, Value::Array(PhpArray::list([Value::Array(entry)]))),
            }
        }
        logs
    }

    /// `sanitizeLogs($logs)`: deprecations grouped by severity, line, file
    /// and message, and silenced errors by message, with their count.
    fn sanitize_logs(logs: Vec<PhpArray>) -> PhpArray {
        let mut sanitized: Vec<(Option<Vec<u8>>, PhpArray)> = Vec::new();
        let mut silenced: Vec<usize> = Vec::new();
        let add_count = |log: &mut PhpArray, by: i64| {
            let count = log
                .get(&Key::from("errorCount"))
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
            log.insert("errorCount", Value::Int(count + by));
        };

        for log in logs {
            if !is_silenced_or_deprecation_error_log(&log) {
                sanitized.push((None, log));
                continue;
            }

            let message = [
                b"_".as_slice(),
                log.get(&Key::from("message"))
                    .and_then(Value::to_php_string)
                    .unwrap_or_default()
                    .as_bytes(),
            ]
            .concat();
            let Some(exception) = exception_of(&log) else {
                continue;
            };

            if is_silenced(&exception) {
                let id = object_id(&exception);
                if silenced.contains(&id) {
                    continue;
                }
                silenced.push(id);
                let key = Some([b"m".as_slice(), &message].concat());
                let at = if let Some(at) = sanitized.iter().position(|(k, _)| *k == key) {
                    at
                } else {
                    let mut log = log;
                    if !log.contains_key(&Key::from("errorCount")) {
                        log.insert("errorCount", Value::Int(0));
                    }
                    if !log.contains_key(&Key::from("scream")) {
                        log.insert("scream", Value::Bool(true));
                    }
                    sanitized.push((key, log));
                    sanitized.len() - 1
                };
                add_count(&mut sanitized[at].1, silenced_count(&exception));
                continue;
            }

            let error_id = [
                b"h".as_slice(),
                format!(
                    "{}/{}/",
                    int_of(&exception, "getSeverity", "\0*\0severity"),
                    int_of(&exception, "getLine", "\0*\0line"),
                )
                .as_bytes(),
                text_of(&exception, "getFile", "\0*\0file").as_bytes(),
                b"\0",
                &message,
            ]
            .concat();
            let key = Some(error_id);
            if let Some(at) = sanitized.iter().position(|(k, _)| *k == key) {
                add_count(&mut sanitized[at].1, 1);
            } else {
                let mut log = log;
                if !log.contains_key(&Key::from("errorCount")) {
                    log.insert("errorCount", Value::Int(1));
                }
                if !log.contains_key(&Key::from("scream")) {
                    log.insert("scream", Value::Bool(false));
                }
                sanitized.push((key, log));
            }
        }

        PhpArray::list(sanitized.into_iter().map(|(_, log)| Value::Array(log)))
    }

    /// `computeErrorsCount($containerDeprecationLogs)`.
    fn compute_errors_count(
        logger: &dyn DebugLoggerInterface,
        request: Option<&RequestHandle>,
        container_deprecation_logs: &[PhpArray],
    ) -> PhpArray {
        let mut silenced: Vec<usize> = Vec::new();
        let mut deprecation_count = 0;
        let mut warning_count = 0;
        let mut scream_count = 0;
        let mut priorities: Vec<(i64, i64, Value)> = Vec::new();

        let error_count = logger.count_errors(request);
        for log in logger.get_logs(request) {
            let priority = log
                .get(&Key::from("priority"))
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
            let name = log
                .get(&Key::from("priorityName"))
                .cloned()
                .unwrap_or_default();
            match priorities.iter_mut().find(|(p, _, _)| *p == priority) {
                Some(entry) => entry.1 += 1,
                None => priorities.push((priority, 1, name.clone())),
            }
            if matches!(&name, Value::String(s) if s.as_bytes() == b"WARNING" || s.as_bytes() == b"warning")
            {
                warning_count += 1;
            }

            if is_silenced_or_deprecation_error_log(&log)
                && let Some(exception) = exception_of(&log)
            {
                if is_silenced(&exception) {
                    let id = object_id(&exception);
                    if silenced.contains(&id) {
                        continue;
                    }
                    silenced.push(id);
                    scream_count += silenced_count(&exception);
                } else {
                    deprecation_count += 1;
                }
            }
        }

        for log in container_deprecation_logs {
            if let Some(exception) = exception_of(log) {
                deprecation_count += silenced_count(&exception);
            }
        }

        priorities.sort_by_key(|(p, _, _)| *p);
        let mut by_priority = PhpArray::new();
        for (priority, count, name) in priorities {
            let mut entry = PhpArray::new();
            entry.insert("count", Value::Int(count));
            entry.insert("name", name);
            by_priority.insert(priority, Value::Array(entry));
        }

        let mut count = PhpArray::new();
        count.insert("error_count", Value::Int(error_count));
        count.insert("deprecation_count", Value::Int(deprecation_count));
        count.insert("warning_count", Value::Int(warning_count));
        count.insert("scream_count", Value::Int(scream_count));
        count.insert("priorities", Value::Array(by_priority));
        count
    }
}

impl DataCollectorInterface for LoggerDataCollector {
    /// `collect()` without the collected request's handle: the logs of
    /// every request are read (see [`Self::collect_handle`]).
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        self.current_request = None;
    }

    /// `collect()`: a request other than the main request is kept, for
    /// its logs only.
    fn collect_handle(
        &mut self,
        request: &RequestHandle,
        _response: &mut Response,
        _exception: Option<&Throwable>,
    ) {
        self.current_request = self.request_stack.as_ref().and_then(|stack| {
            let main = stack.get_main_request();
            (!main.is_some_and(|m| m.same(request))).then(|| request.clone())
        });
    }

    fn get_name(&self) -> String {
        "logger".to_owned()
    }

    fn reset(&mut self) {
        self.base.reset();
        self.current_request = None;
        self.processed_logs = None;
    }
}

impl LateDataCollectorInterface for LoggerDataCollector {
    fn late_collect(&mut self) {
        if let Some(logger) = self.logger.clone() {
            let request = self.current_request.clone();
            let container_deprecation_logs = self.get_container_deprecation_logs();
            let mut data =
                Self::compute_errors_count(&*logger, request.as_ref(), &container_deprecation_logs);
            // get compiler logs later (only when they are needed) to improve performance
            data.insert("compiler_logs", Value::Array(PhpArray::new()));
            data.insert(
                "compiler_logs_filepath",
                Value::string(format!(
                    "{}Compiler.log",
                    self.container_path_prefix.as_deref().unwrap_or("")
                )),
            );
            let mut logs = logger.get_logs(request.as_ref());
            logs.extend(container_deprecation_logs);
            data.insert("logs", Value::Array(Self::sanitize_logs(logs)));
            self.base.data = self
                .base
                .clone_var_with(&Value::Array(data), Self::get_casters())
                .to_value();
        }
        self.current_request = None;
        self.processed_logs = None;
    }
}

impl ProfiledCollector for LoggerDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    template_getters! { self, _arguments;
        "getLogs" => self.get_logs(),
        "getProcessedLogs" => {
            let logs = self.clone().get_processed_logs();
            Value::Array(PhpArray::list(logs.into_iter().map(Value::Array)))
        },
        "getFilters" => Value::Array(self.clone().get_filters()),
        "getPriorities" => self.get_priorities(),
        "countErrors" => Value::Int(Self::count_errors(self)),
        "countDeprecations" => Value::Int(self.count_deprecations()),
        "countWarnings" => Value::Int(self.count_warnings()),
        "countScreams" => Value::Int(self.count_screams()),
        "getCompilerLogs" => self.clone().get_compiler_logs().to_value(),
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn late_collect(&mut self) -> bool {
        LateDataCollectorInterface::late_collect(self);
        true
    }

    fn count_errors(&self) -> Option<i64> {
        Some(Self::count_errors(self))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
