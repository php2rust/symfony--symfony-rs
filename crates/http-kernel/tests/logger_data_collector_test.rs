//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\LoggerDataCollectorTest.php.
//!
//! The mocked `DebugLoggerInterface` records the request each call gets;
//! the `Deprecations.log` test writes to a directory of its own (upstream's
//! `Tests/DataCollector` must not be written to), and
//! `testCollectWithUnexpectedFormat` reads upstream's `Compiler.log`.
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/LoggerDataCollectorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpObject, Value};
use php2rs_rustfony_http_kernel::data_collector::{
    DataCollectorInterface, LateDataCollectorInterface, LoggerDataCollector,
};
use php2rs_rustfony_http_kernel::log::DebugLoggerInterface;
use rstest::rstest;
use symfony_error_handler::exception::silenced_error_context::SilencedErrorContext;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;
use symfony_var_dumper::{CliDumper, Data, DataDumperInterface as _};

use crate::http_cache::CacheDir;

const E_USER_WARNING: i64 = 512;
const E_DEPRECATED: i64 = 8192;
const E_USER_DEPRECATED: i64 = 16384;

/// The mocked `DebugLoggerInterface`: its answers, and the request each
/// `countErrors()` and `getLogs()` call got.
#[derive(Default)]
struct MockLogger {
    count: i64,
    logs: Vec<PhpArray>,
    count_calls: Mutex<Vec<Option<RequestHandle>>>,
    logs_calls: Mutex<Vec<Option<RequestHandle>>>,
}

impl MockLogger {
    fn new(count: i64, logs: Vec<PhpArray>) -> Arc<Self> {
        Arc::new(Self {
            count,
            logs,
            ..Self::default()
        })
    }

    /// The calls of `countErrors()` and `getLogs()`, each `true` when it
    /// got `expected` (`null` or the same request).
    fn calls(&self, expected: Option<&RequestHandle>) -> (Vec<bool>, Vec<bool>) {
        let matches = |calls: &Mutex<Vec<Option<RequestHandle>>>| {
            calls
                .lock()
                .unwrap()
                .iter()
                .map(|r| match (r, expected) {
                    (None, None) => true,
                    (Some(a), Some(b)) => a.same(b),
                    _ => false,
                })
                .collect()
        };
        (matches(&self.count_calls), matches(&self.logs_calls))
    }
}

impl DebugLoggerInterface for MockLogger {
    fn get_logs(&self, request: Option<&RequestHandle>) -> Vec<PhpArray> {
        self.logs_calls.lock().unwrap().push(request.cloned());
        self.logs.clone()
    }

    fn count_errors(&self, request: Option<&RequestHandle>) -> i64 {
        self.count_calls.lock().unwrap().push(request.cloned());
        self.count
    }

    fn clear(&self) {}
}

/// `new \ErrorException($message, 0, $severity)`: its properties as
/// `(array)` gives them.
#[derive(Debug)]
struct ErrorException {
    message: &'static str,
    severity: i64,
}

impl PhpObject for ErrorException {
    fn class(&self) -> &'static str {
        "ErrorException"
    }

    fn properties(&self) -> PhpArray {
        let mut a = PhpArray::new();
        a.insert("\0*\0message", Value::string(self.message));
        a.insert("\0Exception\0string", Value::string(""));
        a.insert("\0*\0code", Value::Int(0));
        a.insert("\0*\0file", Value::string(file!()));
        a.insert("\0*\0line", Value::Int(1));
        a.insert("\0Exception\0trace", Value::Array(PhpArray::new()));
        a.insert("\0Exception\0previous", Value::Null);
        a.insert("\0*\0severity", Value::Int(self.severity));
        a
    }

    fn instance_of(&self, class: &str) -> bool {
        ["ErrorException", "Exception", "Throwable", "Stringable"].contains(&class)
    }
}

fn error_exception(message: &'static str, severity: i64) -> Value {
    Value::new_object(ErrorException { message, severity })
}

fn silenced(line: i64) -> Value {
    Value::new_object(SilencedErrorContext::new(E_USER_WARNING, file!(), line))
}

fn s(text: &str) -> Value {
    Value::string(text)
}

/// `['message' => ..., 'context' => ..., 'priority' => 100,
/// 'priorityName' => 'DEBUG']` and the extra entries.
fn log(message: &str, context: PhpArray, extra: &[(&str, Value)]) -> PhpArray {
    let mut a = PhpArray::new();
    a.insert("message", s(message));
    a.insert("context", Value::Array(context));
    a.insert("priority", Value::Int(100));
    a.insert("priorityName", s("DEBUG"));
    for (k, v) in extra {
        a.insert(*k, v.clone());
    }
    a
}

fn context(entries: &[(&str, Value)]) -> PhpArray {
    let mut a = PhpArray::new();
    for (k, v) in entries {
        a.insert(*k, v.clone());
    }
    a
}

fn exception(e: Value) -> PhpArray {
    context(&[("exception", e)])
}

fn list(values: &[Value]) -> Value {
    Value::Array(PhpArray::list(values.iter().cloned()))
}

fn scream(count: i64, scream: bool) -> [(&'static str, Value); 2] {
    [
        ("errorCount", Value::Int(count)),
        ("scream", Value::Bool(scream)),
    ]
}

#[test]
fn testCollectWithUnexpectedFormat() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/symfony/http-kernel/Tests/DataCollector/"
    );
    if !std::path::Path::new(dir).join("Compiler.log").is_file() {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return;
    }
    let logger = MockLogger::new(123, Vec::new());

    let mut c = LoggerDataCollector::new(Some(logger.clone()), Some(dir.to_owned()), None);
    c.late_collect();
    let compiler_logs = c.get_compiler_logs().get_value(true);
    let Value::Array(compiler_logs) = compiler_logs else {
        panic!("an array");
    };
    let messages = |messages: &[&str]| {
        list(
            &messages
                .iter()
                .map(|m| Value::Array(context(&[("message", s(m))])))
                .collect::<Vec<_>>(),
        )
    };

    assert_eq!(
        (
            Some(messages(&[
                "Removed service \"Psr\\Container\\ContainerInterface\"; reason: private alias.",
                "Removed service \"Symfony\\Component\\DependencyInjection\\ContainerInterface\"; reason: private alias.",
            ])),
            Some(messages(&["Some custom logging message", "With ending :"])),
            (vec![true], vec![true, true]),
        ),
        (
            compiler_logs
                .get(&Key::from(
                    "Symfony\\Component\\DependencyInjection\\Compiler\\RemovePrivateAliasesPass"
                ))
                .cloned(),
            compiler_logs
                .get(&Key::from("Unknown Compiler Pass"))
                .cloned(),
            logger.calls(None),
        )
    );
}

#[test]
fn testCollectFromDeprecationsLog() {
    let dir = CacheDir::new();
    let container_path_prefix = format!("{}/", dir.0.to_string_lossy());
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = dir.0.join("Deprecations.log");
    let mut trace_frame = PhpArray::new();
    trace_frame.insert(
        "file",
        s("/home/hamza/project/contrib/sf/src/Controller/DefaultController.php"),
    );
    trace_frame.insert("line", Value::Int(9));
    trace_frame.insert("function", s("spl_autoload_call"));
    let mut entry = PhpArray::new();
    entry.insert("type", Value::Int(16384));
    entry.insert(
        "message",
        s("The \"Symfony\\Bundle\\FrameworkBundle\\Controller\\Controller\" class is deprecated since Symfony 4.2, use Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController instead."),
    );
    entry.insert(
        "file",
        s("/home/hamza/project/contrib/sf/vendor/symfony/framework-bundle/Controller/Controller.php"),
    );
    entry.insert("line", Value::Int(17));
    entry.insert("trace", list(&[Value::Array(trace_frame)]));
    entry.insert("count", Value::Int(1));
    std::fs::write(
        &path,
        php2rs_compatibility_tools::value::serialize::serialize(&list(&[Value::Array(entry)]))
            .as_bytes(),
    )
    .unwrap();

    let logger = MockLogger::new(0, Vec::new());
    let mut c = LoggerDataCollector::new(Some(logger.clone()), Some(container_path_prefix), None);
    c.late_collect();

    let processed_logs = c.get_processed_logs();
    let mtime = std::fs::metadata(&path)
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let expected_time = php2rs_compatibility_tools::date::DateTimeImmutable::new("now", None)
        .unwrap()
        .set_timestamp(i64::try_from(mtime).unwrap())
        .format("Y-m-d\\TH:i:s.vP");
    let get = |key: &str| processed_logs[0].get(&Key::from(key)).cloned();
    let is_data = |key: &str| get(key).is_some_and(|v| Data::from_value(&v).is_some());

    assert_eq!(
        (
            1,
            Some(s("deprecation")),
            Some(Value::Int(1)),
            Some(s(&expected_time)),
            Some(Value::Int(100)),
            Some(s("DEBUG")),
            Some(Value::Null),
            true,
            true,
            (vec![true], vec![true, true]),
        ),
        (
            processed_logs.len(),
            get("type"),
            get("errorCount"),
            get("timestamp"),
            get("priority"),
            get("priorityName"),
            get("channel"),
            is_data("message"),
            is_data("context"),
            logger.calls(None),
        )
    );
}

#[test]
fn testWithMainRequest() {
    let main_request = Handle::new(Request::default());
    let stack = RequestStack::default();
    stack.push(main_request.clone());

    let logger = MockLogger::new(0, Vec::new());
    let mut c = LoggerDataCollector::new(
        Some(logger.clone()),
        Some(format!("{}/", env!("CARGO_MANIFEST_DIR"))),
        Some(stack),
    );

    c.collect_handle(&main_request, &mut Response::default(), None);
    c.late_collect();

    assert_eq!((vec![true], vec![true, true]), logger.calls(None));
}

#[test]
fn testWithSubRequest() {
    let main_request = Handle::new(Request::default());
    let sub_request = Handle::new(Request::default());
    let stack = RequestStack::default();
    stack.push(main_request);
    stack.push(sub_request.clone());

    let logger = MockLogger::new(0, Vec::new());
    let mut c = LoggerDataCollector::new(
        Some(logger.clone()),
        Some(format!("{}/", env!("CARGO_MANIFEST_DIR"))),
        Some(stack),
    );

    c.collect_handle(&sub_request, &mut Response::default(), None);
    c.late_collect();

    assert_eq!(
        (vec![true], vec![true, true]),
        logger.calls(Some(&sub_request))
    );
}

/// `getLogs()->getValue(true)` with each context exception as its
/// `[message, severity]` (an `\ErrorException`) or `[severity]` (a
/// `SilencedErrorContext`).
fn logs_with_exceptions(c: &LoggerDataCollector) -> Value {
    let logs = c.get_logs();
    let Some(Value::Array(logs)) = Data::from_value(&logs).map(|d| d.get_value(true)) else {
        return logs;
    };
    let mut out = PhpArray::new();
    for (key, log) in logs.iter() {
        let mut log = match log {
            Value::Array(log) => log.clone(),
            other => {
                out.insert(key.clone(), other.clone());
                continue;
            }
        };
        if let Some(Value::Array(mut context)) = log.get(&Key::from("context")).cloned()
            && let Some(Value::Array(e)) = context.get(&Key::from("exception")).cloned()
        {
            let get = |k: &str| e.get(&Key::from(k)).cloned().unwrap_or_default();
            let replaced = if e.contains_key(&Key::from("\0*\0message")) {
                list(&[get("\0*\0message"), get("\0*\0severity")])
            } else {
                list(&[get(
                    "\0Symfony\\Component\\ErrorHandler\\Exception\\SilencedErrorContext\0severity",
                )])
            };
            context.insert("exception", replaced);
            log.insert("context", Value::Array(context));
        }
        out.insert(key.clone(), Value::Array(log));
    }
    Value::Array(out)
}

fn priorities(count: i64) -> Value {
    let mut entry = PhpArray::new();
    entry.insert("count", Value::Int(count));
    entry.insert("name", s("DEBUG"));
    let mut a = PhpArray::new();
    a.insert(100, Value::Array(entry));
    Value::Array(a)
}

#[rstest]
#[case::simple_log(
    1,
    vec![log("foo", PhpArray::new(), &[])],
    vec![log("foo", PhpArray::new(), &[])],
    0,
    0,
    None
)]
#[case::log_with_a_context(
    1,
    vec![log("foo", context(&[("foo", s("bar"))]), &[])],
    vec![log("foo", context(&[("foo", s("bar"))]), &[])],
    0,
    0,
    None
)]
#[case::logs_with_some_deprecations(
    1,
    vec![
        log("foo3", exception(error_exception("warning", E_USER_WARNING)), &[]),
        log("foo", exception(error_exception("deprecated", E_DEPRECATED)), &[]),
        log("foo2", exception(error_exception("deprecated", E_USER_DEPRECATED)), &[]),
    ],
    vec![
        log("foo3", exception(list(&[s("warning"), Value::Int(E_USER_WARNING)])), &[]),
        log("foo", exception(list(&[s("deprecated"), Value::Int(E_DEPRECATED)])), &scream(1, false)),
        log("foo2", exception(list(&[s("deprecated"), Value::Int(E_USER_DEPRECATED)])), &scream(1, false)),
    ],
    2,
    0,
    Some(priorities(3))
)]
#[case::logs_with_some_silent_errors(
    1,
    vec![
        log("foo3", exception(error_exception("warning", E_USER_WARNING)), &[]),
        log("foo3", exception(silenced(1)), &[]),
        log("0", exception(silenced(2)), &[]),
    ],
    vec![
        log("foo3", exception(list(&[s("warning"), Value::Int(E_USER_WARNING)])), &[]),
        log("foo3", exception(list(&[Value::Int(E_USER_WARNING)])), &scream(1, true)),
        log("0", exception(list(&[Value::Int(E_USER_WARNING)])), &scream(1, true)),
    ],
    0,
    2,
    None
)]
fn testCollect(
    #[case] nb: i64,
    #[case] logs: Vec<PhpArray>,
    #[case] expected_logs: Vec<PhpArray>,
    #[case] expected_deprecation_count: i64,
    #[case] expected_scream_count: i64,
    #[case] expected_priorities: Option<Value>,
) {
    let logger = MockLogger::new(nb, logs);

    let mut c = LoggerDataCollector::new(Some(logger.clone()), None, None);
    c.late_collect();

    let priorities = expected_priorities.as_ref().map(|_| {
        let p = c.get_priorities();
        Data::from_value(&p).map_or_else(|| p.clone(), |d| d.get_value(true))
    });

    assert_eq!(
        (
            "logger".to_owned(),
            nb,
            Value::Array(PhpArray::list(expected_logs.into_iter().map(Value::Array))),
            expected_deprecation_count,
            expected_scream_count,
            expected_priorities,
            (vec![true], vec![true, true]),
        ),
        (
            c.get_name(),
            c.count_errors(),
            logs_with_exceptions(&c),
            c.count_deprecations(),
            c.count_screams(),
            priorities,
            logger.calls(None),
        )
    );
}

/// `provideDeprecations()`: the deprecation, and where it is.
fn deprecation(silenced: bool) -> Value {
    const FILE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/logger_data_collector_test.rs"
    );
    if !silenced {
        return Value::new_object(Located(ErrorException {
            message: "deprecated",
            severity: E_USER_DEPRECATED,
        }));
    }
    let frame = context(&[
        ("file", s(FILE)),
        ("line", Value::Int(1)),
        ("function", s("provideDeprecations")),
        (
            "class",
            s("Symfony\\Component\\HttpKernel\\Tests\\DataCollector\\LoggerDataCollectorTest"),
        ),
        ("type", s("::")),
    ]);
    Value::new_object(
        SilencedErrorContext::new(E_USER_DEPRECATED, FILE, 1)
            .with_trace(PhpArray::list([Value::Array(frame)])),
    )
}

/// An `\\ErrorException` made on the first line of this file.
#[derive(Debug)]
struct Located(ErrorException);

impl PhpObject for Located {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        let mut a = self.0.properties();
        a.insert(
            "\0*\0file",
            s(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/logger_data_collector_test.rs"
            )),
        );
        let mut frame = PhpArray::new();
        frame.insert("function", s("provideDeprecations"));
        a.insert(
            "\0Exception\0trace",
            Value::Array(PhpArray::list([Value::Array(frame)])),
        );
        a
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.instance_of(class)
    }
}

#[rstest]
#[case::error_exception(deprecation(false))]
#[case::silenced_error_context(deprecation(true))]
fn testDeprecationTracesHaveNoSourceExcerpts(#[case] deprecation: Value) {
    let mut warning = log(
        "warning",
        exception(Value::new_object(Located(ErrorException {
            message: "warning",
            severity: E_USER_WARNING,
        }))),
        &[],
    );
    warning.insert("priority", Value::Int(300));
    warning.insert("priorityName", s("WARNING"));
    let logger = MockLogger::new(
        0,
        vec![log("deprecated", exception(deprecation), &[]), warning],
    );

    let mut c = LoggerDataCollector::new(Some(logger), None, None);
    c.late_collect();

    let mut dumper = CliDumper::new(None, None, 0);
    dumper.set_colors(false);
    let logs = c.get_logs();
    let logs = Data::from_value(&logs).unwrap();
    let mut trace = |index: i64| {
        let mut data = logs.seek(&Key::Int(index)).unwrap();
        for key in ["context", "exception", "trace"] {
            let next = data.seek(&Key::from(key));
            data = next.unwrap_or_else(|| panic!("no {key}"));
        }
        let dump = dumper.dump(&data, true).unwrap().unwrap();
        dump.to_string_lossy().into_owned()
    };
    let (deprecated, warning) = (trace(0), trace(1));

    assert!(
        string_matches_format(
            b"{\n  %slogger_data_collector_test.rs:%d\n%A}\n",
            deprecated.as_bytes()
        ),
        "{deprecated}"
    );
    assert!(!deprecated.contains('›'), "{deprecated}");
    assert!(warning.contains('›'), "{warning}");
}

#[test]
fn testWarningCount() {
    let record = |message: &str, priority: i64, name: &str| {
        let mut a = PhpArray::new();
        a.insert("message", s(message));
        a.insert("priority", Value::Int(priority));
        a.insert("priorityName", s(name));
        a
    };
    let logger = MockLogger::new(
        0,
        vec![
            record("Monolog warning record", 300, "WARNING"),
            record("HttpKernel logger warning record", 300, "warning"),
            record("Monolog debug record", 100, "DEBUG"),
            record("HttpKernel logger debug record", 100, "debug"),
        ],
    );

    let mut c = LoggerDataCollector::new(Some(logger), None, None);
    c.late_collect();

    assert_eq!(2, c.count_warnings());
}

/// `WakingPayload` is read as `__PHP_Incomplete_Class`: the port has no
/// class that the log could wake.
#[test]
fn testDeprecationsLogIsReadWithoutInstantiatingObjects() {
    let dir = CacheDir::new();
    std::fs::create_dir_all(&dir.0).unwrap();
    std::fs::write(
        dir.0.join("Deprecations.log"),
        concat!(
            "a:1:{i:0;a:6:{s:4:\"type\";i:16384;",
            "s:7:\"message\";s:30:\"The \"Foo\" class is deprecated.\";",
            "s:4:\"file\";s:41:\"/app/src/Controller/DefaultController.php\";",
            "s:4:\"line\";i:9;s:5:\"trace\";a:1:{i:0;a:3:{",
            "s:4:\"file\";s:19:\"/app/src/Kernel.php\";s:4:\"line\";i:9;",
            "s:4:\"args\";a:1:{i:0;O:13:\"WakingPayload\":0:{}}}}",
            "s:5:\"count\";i:1;}}",
        ),
    )
    .unwrap();

    let logger = MockLogger::new(0, Vec::new());
    let mut c = LoggerDataCollector::new(
        Some(logger.clone()),
        Some(format!("{}/", dir.0.to_string_lossy())),
        None,
    );
    c.late_collect();

    assert_eq!(1, c.get_processed_logs().len());
    let (count_errors, get_logs) = logger.calls(None);
    assert_eq!((1, 2), (count_errors.len(), get_logs.len()));
}

/// A logger whose logs change, and the requests `getLogs()` got.
#[derive(Default)]
struct ChangingLogger {
    logs: Mutex<Vec<PhpArray>>,
    seen_requests: Mutex<Vec<Option<RequestHandle>>>,
}

impl ChangingLogger {
    fn set(&self, second: i64, message: &str) {
        let mut log = PhpArray::new();
        log.insert(
            "timestamp_rfc3339",
            s(&format!("2026-01-01T00:00:0{second}.000+00:00")),
        );
        log.insert("priority", Value::Int(200));
        log.insert("priorityName", s("INFO"));
        log.insert("channel", s("app"));
        log.insert("message", s(message));
        log.insert("context", Value::Array(PhpArray::new()));
        *self.logs.lock().unwrap() = vec![log];
        self.seen_requests.lock().unwrap().clear();
    }

    fn first_request(&self) -> Option<RequestHandle> {
        self.seen_requests.lock().unwrap()[0].clone()
    }
}

impl DebugLoggerInterface for ChangingLogger {
    fn get_logs(&self, request: Option<&RequestHandle>) -> Vec<PhpArray> {
        self.seen_requests.lock().unwrap().push(request.cloned());
        self.logs.lock().unwrap().clone()
    }

    fn count_errors(&self, _: Option<&RequestHandle>) -> i64 {
        0
    }

    fn clear(&self) {}
}

#[test]
fn testResetClearsProcessedLogsAndCurrentRequest() {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(Request::default()));
    let sub_request = Handle::new(Request::default());
    let logger = Arc::new(ChangingLogger::default());
    logger.set(0, "first");
    let message = |c: &mut LoggerDataCollector| {
        let message = c.get_processed_logs()[0]
            .get(&Key::from("message"))
            .cloned()
            .unwrap();
        Data::from_value(&message).unwrap().get_value(false)
    };

    let mut c = LoggerDataCollector::new(Some(logger.clone()), None, Some(request_stack));
    c.collect_handle(&sub_request, &mut Response::default(), None);
    c.late_collect();

    assert_eq!(s("first"), message(&mut c));
    assert!(logger.first_request().unwrap().same(&sub_request));

    c.reset();
    assert_eq!(0, c.get_processed_logs().len());

    logger.set(1, "second");
    c.collect_handle(&sub_request, &mut Response::default(), None);
    c.reset();
    assert_eq!(0, c.get_processed_logs().len());
    c.late_collect();

    assert!(logger.first_request().is_none());
    assert_eq!(s("second"), message(&mut c));
}
