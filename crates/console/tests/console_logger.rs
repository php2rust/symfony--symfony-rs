//! Port of the `ConsoleLogger` tests.
//!
//! `testThrowsOnInvalidLevel` is `n/a`: psr-log's level is a closed enum.
//!
//! Upstream: symfony/console Tests/Logger/ConsoleLoggerTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_compatibility_tools::{date as php_date, value as php_value};
use php2rs_rustfony_console::logger::console_logger::ConsoleLogger;
use php2rs_rustfony_console::output::output::{
    BufferedOutput, VERBOSITY_DEBUG, VERBOSITY_NORMAL, VERBOSITY_QUIET, VERBOSITY_VERBOSE,
    VERBOSITY_VERY_VERBOSE,
};
use php2rs_rustfony_console::output::shared_output::SharedOutputRef;
use psr_log::{ContextValue, LogLevel, LoggerInterface, context};
use rstest::rstest;

/// `DummyOutput`: a `BufferedOutput` whose `getLogs()` reads the lines
/// back as `"level message"`.
struct DummyOutput(Arc<Mutex<BufferedOutput>>);

impl DummyOutput {
    /// `getLogs()`.
    fn get_logs(&self) -> Vec<String> {
        let fetched = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .fetch();
        let pattern = fancy_regex::Regex::new(r"^\[(.*)\] (.*)").expect("regex");
        fetched
            .trim()
            .lines()
            .map(|message| {
                let matches = pattern.captures(message).ok().flatten();
                let group = |n| {
                    matches
                        .as_ref()
                        .and_then(|m| m.get(n))
                        .map_or("", |m| m.as_str())
                        .to_owned()
                };
                format!("{} {}", group(1), group(2))
            })
            .collect()
    }
}

/// `getLogger()`: every level at normal verbosity, on a verbose
/// `DummyOutput`.
fn get_logger() -> (ConsoleLogger, DummyOutput) {
    let output = Arc::new(Mutex::new(BufferedOutput::new(
        Some(VERBOSITY_VERBOSE),
        false,
        None,
    )));
    let shared: SharedOutputRef = output.clone();
    let map: Vec<(LogLevel, i64)> = LogLevel::ALL
        .iter()
        .map(|&level| (level, VERBOSITY_NORMAL))
        .collect();
    (ConsoleLogger::new(shared, &map, &[]), DummyOutput(output))
}

fn buffered(verbosity: Option<i64>) -> (SharedOutputRef, Arc<Mutex<BufferedOutput>>) {
    let output = Arc::new(Mutex::new(BufferedOutput::new(verbosity, false, None)));
    (output.clone(), output)
}

/// `provideOutputMappingParams()`.
#[rstest]
#[case::emergency_normal(LogLevel::Emergency, VERBOSITY_NORMAL, true, &[])]
#[case::warning_normal(LogLevel::Warning, VERBOSITY_NORMAL, true, &[])]
#[case::info_normal(LogLevel::Info, VERBOSITY_NORMAL, false, &[])]
#[case::debug_normal(LogLevel::Debug, VERBOSITY_NORMAL, false, &[])]
#[case::info_verbose(LogLevel::Info, VERBOSITY_VERBOSE, false, &[])]
#[case::info_very_verbose(LogLevel::Info, VERBOSITY_VERY_VERBOSE, true, &[])]
#[case::debug_very_verbose(LogLevel::Debug, VERBOSITY_VERY_VERBOSE, false, &[])]
#[case::debug_debug(LogLevel::Debug, VERBOSITY_DEBUG, true, &[])]
#[case::alert_quiet(LogLevel::Alert, VERBOSITY_QUIET, false, &[])]
#[case::emergency_quiet(LogLevel::Emergency, VERBOSITY_QUIET, false, &[])]
#[case::alert_quiet_map(LogLevel::Alert, VERBOSITY_QUIET, false, &[(LogLevel::Emergency, VERBOSITY_QUIET)])]
#[case::emergency_quiet_map(LogLevel::Emergency, VERBOSITY_QUIET, true, &[(LogLevel::Emergency, VERBOSITY_QUIET)])]
fn testOutputMapping(
    #[case] log_level: LogLevel,
    #[case] output_verbosity: i64,
    #[case] is_output: bool,
    #[case] add_verbosity_level_map: &[(LogLevel, i64)],
) {
    let (shared, out) = buffered(Some(output_verbosity));
    let logger = ConsoleLogger::new(shared, add_verbosity_level_map, &[]);
    logger.log(log_level, "foo bar", vec![]);
    let logs = out.lock().unwrap_or_else(PoisonError::into_inner).fetch();
    let expected = if is_output {
        format!("[{log_level}] foo bar\n")
    } else {
        String::new()
    };
    assert_eq!(expected, logs);
}

#[test]
fn testHasErrored() {
    let (shared, _out) = buffered(None);
    let logger = ConsoleLogger::new(shared, &[], &[]);

    assert!(!logger.has_errored());

    logger.warning("foo", vec![]);
    assert!(!logger.has_errored());

    logger.error("bar", vec![]);
    assert!(logger.has_errored());
}

#[test]
fn testImplements() {
    // assertInstanceOf(LoggerInterface::class, ...): the type says it
    let logger: Box<dyn LoggerInterface> = Box::new(get_logger().0);
    logger.debug("", vec![]);
}

/// `$logger->{$level}($message, $context)`.
fn log_by_method(logger: &ConsoleLogger, level: LogLevel, message: &str) {
    let context = context([("user", "Bob")]);
    match level {
        LogLevel::Emergency => logger.emergency(message, context),
        LogLevel::Alert => logger.alert(message, context),
        LogLevel::Critical => logger.critical(message, context),
        LogLevel::Error => logger.error(message, context),
        LogLevel::Warning => logger.warning(message, context),
        LogLevel::Notice => logger.notice(message, context),
        LogLevel::Info => logger.info(message, context),
        LogLevel::Debug => logger.debug(message, context),
    }
}

/// `provideLevelsAndMessages()`.
#[rstest]
#[case::emergency(LogLevel::Emergency, "message of level emergency with context: {user}")]
#[case::alert(LogLevel::Alert, "message of level alert with context: {user}")]
#[case::critical(LogLevel::Critical, "message of level critical with context: {user}")]
#[case::error(LogLevel::Error, "message of level error with context: {user}")]
#[case::warning(LogLevel::Warning, "message of level warning with context: {user}")]
#[case::notice(LogLevel::Notice, "message of level notice with context: {user}")]
#[case::info(LogLevel::Info, "message of level info with context: {user}")]
#[case::debug(LogLevel::Debug, "message of level debug with context: {user}")]
fn testLogsAtAllLevels(#[case] level: LogLevel, #[case] message: &str) {
    let (logger, output) = get_logger();
    log_by_method(&logger, level, message);
    logger.log(level, message, context([("user", "Bob")]));

    let expected = vec![
        format!("{level} message of level {level} with context: Bob"),
        format!("{level} message of level {level} with context: Bob"),
    ];
    assert_eq!(expected, output.get_logs());
}

#[test]
fn testContextReplacement() {
    let (logger, output) = get_logger();
    logger.info(
        "{Message {nothing} {user} {foo.bar} a}",
        context([("user", "Bob"), ("foo.bar", "Bar")]),
    );

    let expected = vec!["info {Message {nothing} Bob Bar a}"];
    assert_eq!(expected, output.get_logs());
}

/// `class DummyTest { __toString(): 'DUMMY' }`.
struct DummyTest;

impl fmt::Display for DummyTest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DUMMY")
    }
}

/// `$logger->warning(new DummyTest())`: a message is a string here, so
/// the object is cast to one first, as PHP casts a `Stringable`.
#[test]
fn testObjectCastToString() {
    let (logger, output) = get_logger();
    logger.warning(&DummyTest.to_string(), vec![]);

    let expected = vec!["warning DUMMY"];
    assert_eq!(expected, output.get_logs());
}

#[test]
fn testContextCanContainAnything() {
    let mut nested = PhpArray::new();
    nested.insert("with object", Value::from(DummyTest.to_string()));
    let resource = php_value::stream::fopen(b"php://memory", b"r")
        .ok()
        .flatten()
        .expect("php://memory");
    let context: Vec<(String, ContextValue)> = vec![
        ("bool".to_owned(), Value::Bool(true).into()),
        ("null".to_owned(), Value::Null.into()),
        ("string".to_owned(), "Foo".into()),
        ("int".to_owned(), Value::Int(0).into()),
        ("float".to_owned(), Value::Float(0.5).into()),
        ("nested".to_owned(), Value::Array(nested).into()),
        (
            "object".to_owned(),
            Value::new_object(php_date::DateTimeImmutable::now()).into(),
        ),
        ("resource".to_owned(), Value::Resource(resource).into()),
    ];

    let (logger, output) = get_logger();
    logger.warning("Crazy context data", context);

    let expected = vec!["warning Crazy context data"];
    assert_eq!(expected, output.get_logs());
}

/// A `LogicException('Fail')`.
#[derive(Debug)]
struct LogicException;

impl fmt::Display for LogicException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Fail")
    }
}

impl std::error::Error for LogicException {}

#[test]
fn testContextExceptionKeyCanBeExceptionOrOtherValues() {
    let (logger, output) = get_logger();
    logger.warning("Random message", context([("exception", "oops")]));
    logger.critical(
        "Uncaught Exception!",
        vec![(
            "exception".to_owned(),
            ContextValue::Exception(Arc::new(LogicException)),
        )],
    );

    let expected = vec!["warning Random message", "critical Uncaught Exception!"];
    assert_eq!(expected, output.get_logs());
}

#[test]
fn testMessageWithATrailingBackslash() {
    let (logger, output) = get_logger();
    logger.error("Cannot write to {dir}", context([("dir", "C:\\")]));

    assert_eq!(["error Cannot write to C:\\"], *output.get_logs());
}
