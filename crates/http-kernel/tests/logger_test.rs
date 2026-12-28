//! Port of Symfony\Component\HttpKernel\Tests\Log\LoggerTest.php.
//!
//! A level is a `psr_log::LogLevel` here: `log('invalid level')` is
//! `Logger::log_named()`. A `\Stringable` message is cast by the logger
//! object's methods (`LoggerObject`), as PHP's string parameter does.
//! testLogsWithoutOutput sets PHP's `error_log` ini setting, which does
//! not exist here (`error_log()` writes to the standard error).
//!
//! Upstream: symfony/http-kernel Tests/Log/LoggerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::object::StringableObject;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::log::logger::{Output, format};
use php2rs_rustfony_http_kernel::log::{Logger, logger_object};
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface, context};
use regex::Regex;
use symfony_http_foundation::request_stack::RequestStack;

/// `setUp()`'s `tempnam()`, removed when dropped (`tearDown()`).
struct TmpFile(String);

impl TmpFile {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir()
            .join(format!("log-{name}-{}", std::process::id()))
            .to_string_lossy()
            .into_owned();
        std::fs::write(&path, "").unwrap();
        Self(path)
    }

    /// `getLogs()`: the lines, in order.
    fn get_logs(&self) -> Vec<String> {
        std::fs::read_to_string(&self.0)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

impl Drop for TmpFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `new Logger($minLevel, $this->tmpFile)`.
fn logger(min_level: &str, file: &TmpFile) -> Logger {
    Logger::new(
        Some(min_level),
        Output::Path(file.0.clone()),
        None,
        None,
        false,
        0,
    )
    .unwrap()
}

fn assert_logs_match(expected: &[String], given: &[String]) {
    for (k, line) in given.iter().enumerate() {
        let pattern = Regex::new(&format!(
            "[0-9]{{4}}-[0-9]{{2}}-[0-9]{{2}}T[0-9]{{2}}:[0-9]{{2}}:[0-9]{{2}}[\\+-][0-9]{{2}}:[0-9]{{2}} {}",
            regex::escape(&expected[k])
        ))
        .unwrap();
        assert!(
            pattern.is_match(line),
            "\"{line}\" do not match expected pattern \"{}\"",
            expected[k]
        );
    }
}

#[test]
fn testImplements() {
    let file = TmpFile::new("implements");
    let logger: Arc<dyn LoggerInterface> = Arc::new(logger("debug", &file));
    let _ = logger;
}

/// `$this->logger->{$level}($message, $context)`.
fn log_at(logger: &Logger, level: LogLevel, message: &str, context: Context) {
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

#[test]
fn testLogsAtAllLevels() {
    // provideLevelsAndMessages()
    for level in LogLevel::ALL {
        let file = TmpFile::new(&format!("levels-{level}"));
        let logger = logger("debug", &file);
        let message = format!("message of level {level} with context: {{user}}");

        log_at(&logger, level, &message, context([("user", "Bob")]));
        logger.log(level, &message, context([("user", "Bob")]));

        let expected = [
            format!("[{level}] message of level {level} with context: Bob"),
            format!("[{level}] message of level {level} with context: Bob"),
        ];
        assert_eq!(2, file.get_logs().len());
        assert_logs_match(&expected, &file.get_logs());
    }
}

#[test]
fn testLogLevelDisabled() {
    let file = TmpFile::new("disabled");
    let logger = logger("info", &file);

    logger.debug("test", context([("user", "Bob")]));
    logger.log(LogLevel::Debug, "test", context([("user", "Bob")]));

    // Will always be true, but asserts than an exception isn't thrown
    assert_eq!(Vec::<String>::new(), file.get_logs());
}

#[test]
fn testThrowsOnInvalidLevel() {
    let file = TmpFile::new("invalid-level");
    let error = logger("debug", &file)
        .log_named("invalid level", "Foo", Context::new())
        .unwrap_err();
    assert_eq!("The log level \"invalid level\" does not exist.", error.0);
}

#[test]
fn testThrowsOnInvalidMinLevel() {
    let error = Logger::new(Some("invalid"), Output::ErrorLog, None, None, false, 0).unwrap_err();
    assert_eq!("The log level \"invalid\" does not exist.", error.0);
}

#[test]
fn testInvalidOutput() {
    let error = Logger::new(
        Some("debug"),
        Output::Path("/".to_owned()),
        None,
        None,
        false,
        0,
    )
    .unwrap_err();
    assert_eq!("Unable to open \"/\".", error.0);
}

#[test]
fn testContextReplacement() {
    let file = TmpFile::new("replacement");
    let logger = logger("debug", &file);
    logger.info(
        "{Message {nothing} {user} {foo.bar} a}",
        context([("user", "Bob"), ("foo.bar", "Bar")]),
    );

    let expected = ["[info] {Message {nothing} Bob Bar a}".to_owned()];
    assert_logs_match(&expected, &file.get_logs());
}

#[test]
fn testObjectCastToString() {
    let file = TmpFile::new("stringable");
    let logger = logger_object(Arc::new(logger("debug", &file)));
    let dummy = Value::new_object(StringableObject::new(
        "Symfony\\Component\\HttpKernel\\Tests\\Log\\DummyTest",
        "DUMMY",
    ));

    logger.call_method("warning", &[dummy]).unwrap().unwrap();

    let expected = ["[warning] DUMMY".to_owned()];
    assert_logs_match(&expected, &file.get_logs());
}

#[test]
fn testContextCanContainAnything() {
    let file = TmpFile::new("anything");
    let logger = logger("debug", &file);
    let dummy = Value::new_object(
        php2rs_compatibility_tools::value::object::GenericObject::new(
            "Symfony\\Component\\HttpKernel\\Tests\\Log\\DummyTest",
            PhpArray::new(),
        ),
    );
    let context: Context = vec![
        ("bool".to_owned(), ContextValue::Value(Value::Bool(true))),
        ("null".to_owned(), ContextValue::Value(Value::Null)),
        ("string".to_owned(), ContextValue::from("Foo")),
        ("int".to_owned(), ContextValue::Value(Value::Int(0))),
        ("float".to_owned(), ContextValue::Value(Value::Float(0.5))),
        (
            "nested".to_owned(),
            ContextValue::Value(Value::Array(php_array!["with object" => dummy])),
        ),
        (
            "object".to_owned(),
            ContextValue::Value(php2rs_compatibility_tools::date::object::DateTime::object(
                php2rs_compatibility_tools::date::DateTimeImmutable::now(),
            )),
        ),
    ];

    logger.warning("Crazy context data", context);

    let expected = ["[warning] Crazy context data".to_owned()];
    assert_logs_match(&expected, &file.get_logs());
}

#[test]
fn testContextExceptionKeyCanBeExceptionOrOtherValues() {
    let file = TmpFile::new("exception");
    let logger = logger("debug", &file);
    logger.warning("Random message", context([("exception", "oops")]));
    logger.critical(
        "Uncaught Exception!",
        vec![(
            "exception".to_owned(),
            ContextValue::Exception(Arc::new(Thrown::new("LogicException", "Fail", 0))),
        )],
    );

    let expected = [
        "[warning] Random message".to_owned(),
        "[critical] Uncaught Exception!".to_owned(),
    ];
    assert_logs_match(&expected, &file.get_logs());
}

#[test]
fn testFormatter() {
    let file = TmpFile::new("formatter");
    let formatter = Arc::new(|level: LogLevel, message: &str, context: &Context| {
        let context: serde_json::Map<String, serde_json::Value> = context
            .iter()
            .map(|(key, value)| {
                let value = match value {
                    ContextValue::String(s) => serde_json::Value::from(s.as_str()),
                    other => serde_json::Value::from(format!("{other:?}")),
                };
                (key.clone(), value)
            })
            .collect();
        serde_json::json!({"level": level.as_str(), "message": message, "context": context})
            .to_string()
    });
    let logger = Logger::new(
        Some("debug"),
        Output::Path(file.0.clone()),
        Some(formatter),
        None,
        false,
        0,
    )
    .unwrap();

    logger.error("An error", context([("foo", "bar")]));
    logger.warning("A warning", context([("baz", "bar")]));
    assert_eq!(
        vec![
            r#"{"level":"error","message":"An error","context":{"foo":"bar"}}"#,
            r#"{"level":"warning","message":"A warning","context":{"baz":"bar"}}"#,
        ],
        file.get_logs()
    );
}

#[test]
fn testRecordedTimestampsHaveMillisecondPrecision() {
    let file = TmpFile::new("milliseconds");
    let logger = Logger::new(
        Some("debug"),
        Output::Path(file.0.clone()),
        None,
        Some(RequestStack::new([])),
        true,
        0,
    )
    .unwrap();
    let millis = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    };

    // Log away from the second boundary: a time truncated to the second
    // would then fall before the measured window.
    while !(2..=900).contains(&(millis() % 1000)) {
        std::thread::sleep(std::time::Duration::from_micros(100));
    }

    let before = millis();
    logger.debug("test", Context::new());
    let after = millis();

    let log = logger.get_logs(None).remove(0);
    let Some(Value::Int(timestamp)) = log.get(&Key::from("timestamp")) else {
        panic!("no timestamp")
    };
    let rfc3339 = log
        .get(&Key::from("timestamp_rfc3339"))
        .and_then(Value::to_php_string)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let recorded =
        DateTimeImmutable::create_from_format("Y-m-d\\TH:i:s.vP", &rfc3339, None).unwrap();

    assert_eq!(*timestamp, recorded.get_timestamp());

    // the recorded time is truncated to the millisecond
    let recorded = u128::try_from(
        recorded.get_timestamp() * 1000 + i64::from(recorded.get_microsecond()) / 1000,
    )
    .unwrap();
    assert!((before..=after).contains(&recorded));
}

/// Not upstream's: `format()` without the date, as `error_log()` gets it.
#[test]
fn format_without_date() {
    assert_eq!(
        "[error] test",
        format(LogLevel::Error, "test", &Context::new(), false)
    );
}
