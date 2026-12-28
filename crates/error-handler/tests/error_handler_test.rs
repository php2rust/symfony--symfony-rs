//! Port of Symfony\Component\ErrorHandler\Tests\ErrorHandlerTest.php.
//!
//! PHP's error functions are `php2rs_rustfony_error_handler::engine`'s; each test
//! runs on its own thread, so it has its own handlers, as each PHPUnit
//! test restores them. `__FILE__` and `__LINE__` are `file!()` and
//! `line!()`: an error raised by a Rust function has the place of its
//! call. `@expr` is `engine::silence()`. PHPUnit's mock loggers count and
//! check their calls ([`MockLogger`]).
//!
//! Not applicable: `testNotice` and `testCallErrorExceptionInfo` (an
//! undefined variable in PHP code, and the PHP stack frames of the
//! `\ErrorException`; PLAN.md decision 23), `testAssertQuietEval` (PHP's
//! `assert()` and its `zend.assertions` settings), `testHandleTriggerDeprecation`
//! (the PHP stack frame of the `trigger_deprecation()` call),
//! `testRenderExceptionLogsTheParentOfAnonymousClasses` and
//! `testRenderExceptionRendersWhenToStringThrows` (an exception of an
//! anonymous PHP class, and one overriding `__toString()`).
//!
//! Upstream: symfony/error-handler Tests/ErrorHandlerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, php_array};
use php2rs_rustfony_error_handler::engine::{
    self, ClassEntry, E_ALL, E_COMPILE_ERROR, E_COMPILE_WARNING, E_CORE_ERROR, E_CORE_WARNING,
    E_DEPRECATED, E_ERROR, E_NOTICE, E_PARSE, E_RECOVERABLE_ERROR, E_USER_DEPRECATED, E_USER_ERROR,
    E_USER_NOTICE, E_USER_WARNING, E_WARNING, ErrorCallable, ExceptionCallable,
};
use php2rs_rustfony_error_handler::error::{self, CLASS_NOT_FOUND_ERROR, FATAL_ERROR};
use php2rs_rustfony_error_handler::error_handler::{
    ExceptionHandler, Levels, Logger, LoggerEntry, LoggerSpec, set_exit_code,
};
use php2rs_rustfony_error_handler::exception::silenced_error_context::SilencedErrorContext;
use php2rs_rustfony_error_handler::{BufferingLogger, ErrorHandler};
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface, NullLogger};
use rstest::rstest;
use symfony_http_foundation::php::{OutputCall, with_output};

use crate::fixtures::{ErrorHandlerThatUsesThePreviousOne, LoggerThatSetAnErrorHandler};

type Check = Box<dyn Fn(LogLevel, &str, &Context) + Send + Sync>;

/// A PHPUnit mock of `LoggerInterface`: `log()` runs `check` and is
/// counted.
struct MockLogger {
    calls: Mutex<usize>,
    check: Check,
}

impl MockLogger {
    fn new(check: impl Fn(LogLevel, &str, &Context) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::new(0),
            check: Box::new(check),
        })
    }

    fn calls(&self) -> usize {
        *self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl LoggerInterface for MockLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        *self.calls.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        (self.check)(level, message, &context);
    }
}

fn logger(l: &Arc<impl LoggerInterface + 'static>) -> Logger {
    Arc::clone(l) as Logger
}

/// `$context['exception']`.
fn context_exception(context: &Context) -> &(dyn std::error::Error + Send + Sync + 'static) {
    match context.iter().find(|(k, _)| k == "exception") {
        Some((_, ContextValue::Exception(e))) => &**e,
        _ => panic!("no exception in the context"),
    }
}

/// `$context['exception']` as a PHP throwable.
fn context_thrown(context: &Context) -> &Thrown {
    context_exception(context)
        .downcast_ref::<Thrown>()
        .expect("a throwable")
}

fn thrown_at(class: &str, message: &str, file: &str, line: u32) -> Thrown {
    Thrown::new(class, message, 0)
        .with_property("file", Value::from(file))
        .with_property("line", Value::Int(i64::from(line)))
}

/// An `$error` array as `error_get_last()` gives it.
fn error_array(r#type: i64, message: &str, file: &str, line: i64) -> PhpArray {
    let mut error = PhpArray::new();
    error.insert("type", Value::Int(r#type));
    error.insert("message", Value::from(message));
    error.insert("file", Value::from(file));
    error.insert("line", Value::Int(line));
    error
}

/// An exception handler recording what it gets (`$args = func_get_args()`).
fn recording_handler() -> (ExceptionHandler, Arc<Mutex<Vec<Thrown>>>) {
    let args = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&args);
    let handler = ExceptionHandler::Callable(ExceptionCallable::closure(Arc::new(move |e| {
        sink.lock().unwrap_or_else(PoisonError::into_inner).push(e);
        Ok(())
    })));
    (handler, args)
}

fn tear_down() {
    set_exit_code(0);
}

/// PHP's `fopen()` for these tests: a missing file raises its warning.
#[track_caller]
fn fopen(filename: &str, mode: &str) -> Result<Option<std::fs::File>, Thrown> {
    let _ = mode;
    if let Ok(file) = std::fs::File::open(filename) {
        return Ok(Some(file));
    }
    engine::warning(&format!(
        "fopen({filename}): Failed to open stream: No such file or directory"
    ))?;
    Ok(None)
}

#[test]
fn testRegister() {
    let handler = ErrorHandler::register(None, true);

    assert!(Arc::ptr_eq(&handler, &ErrorHandler::register(None, true)));

    let new_handler = ErrorHandler::new(None, false);

    assert!(Arc::ptr_eq(
        &handler,
        &ErrorHandler::register(Some(Arc::clone(&new_handler)), false)
    ));
    let h = engine::set_error_handler(Some(ErrorCallable::function("var_dump")), E_ALL);
    engine::restore_error_handler();
    assert_eq!(Some(handler.handle_error_callable()), h);

    assert!(Arc::ptr_eq(
        &new_handler,
        &ErrorHandler::register(Some(Arc::clone(&new_handler)), true)
    ));
    let h = engine::set_error_handler(Some(ErrorCallable::function("var_dump")), E_ALL);
    engine::restore_error_handler();
    assert_eq!(Some(new_handler.handle_error_callable()), h);
    tear_down();
}

#[test]
fn testRegisterWithoutReplaceLeavesForeignHandlersInPlace() {
    let foreign_handler = ErrorCallable::closure(Arc::new(|_, _, _, _| Ok(false)));
    engine::set_error_handler(Some(foreign_handler.clone()), E_ALL);

    let _handler = ErrorHandler::register(None, false);

    let error_handler = engine::set_error_handler(Some(ErrorCallable::function("var_dump")), E_ALL);
    engine::restore_error_handler();
    let exception_handler =
        engine::set_exception_handler(Some(ExceptionCallable::function("var_dump")));
    engine::restore_exception_handler();

    assert_eq!(Some(foreign_handler), error_handler);
    assert_eq!(None, exception_handler);
    tear_down();
}

#[test]
fn testRegisterWithoutReplaceStillDecoratesTheExceptionHandler() {
    let foreign_error_handler = ErrorCallable::closure(Arc::new(|_, _, _, _| Ok(false)));
    let foreign_exception_handler = ExceptionCallable::closure(Arc::new(|_| Ok(())));
    engine::set_error_handler(Some(foreign_error_handler), E_ALL);
    engine::set_exception_handler(Some(foreign_exception_handler));

    let handler = ErrorHandler::register(None, false);

    let exception_handler =
        engine::set_exception_handler(Some(ExceptionCallable::function("var_dump")));
    engine::restore_exception_handler();

    assert_eq!(Some(handler.handle_exception_callable()), exception_handler);
    tear_down();
}

#[test]
fn testErrorGetLast() {
    let logger: Logger = Arc::new(NullLogger);
    let handler = ErrorHandler::register(None, true);
    handler
        .set_default_logger(&logger, Levels::Mask(E_ALL), false)
        .unwrap();
    handler.scream_at(E_ALL, false);

    engine::silence(|| engine::trigger_error("Hello", E_USER_WARNING)).unwrap();
    let line = i64::from(line!()) - 1;
    let expected = engine::LastError {
        r#type: E_USER_WARNING,
        message: PhpString::from("Hello"),
        file: PhpString::from(file!()),
        line,
    };
    assert_eq!(Some(expected), engine::error_get_last());
    tear_down();
}

#[test]
fn testFailureCall() {
    let e = ErrorHandler::call(|| fopen("unknown.txt", "r")).unwrap_err();

    assert_eq!("ErrorException", e.class);
    assert_eq!(
        b"fopen(unknown.txt): Failed to open stream: No such file or directory".as_slice(),
        e.message.as_bytes()
    );
    tear_down();
}

#[test]
fn testCallRestoreErrorHandler() {
    let mut prev = engine::set_error_handler(Some(ErrorCallable::function("var_dump")), E_ALL);
    match ErrorHandler::call(|| fopen("unknown.txt", "r")) {
        Err(e) => {
            assert_eq!("ErrorException", e.class);
            prev = engine::set_error_handler(prev, E_ALL);
            engine::restore_error_handler();
        }
        Ok(_) => panic!("An \\ErrorException should have been raised"),
    }
    engine::restore_error_handler();

    assert_eq!(Some(ErrorCallable::function("var_dump")), prev);
    tear_down();
}

#[test]
fn testSuccessCall() {
    let dir = std::env::temp_dir().join(format!("sf_error_handler_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let filename = dir.join("testSuccessCall");
    std::fs::write(&filename, b"").unwrap();

    let file = ErrorHandler::call(|| fopen(filename.to_str().unwrap(), "r")).unwrap();
    assert!(file.is_some());

    std::fs::remove_file(&filename).unwrap();
    tear_down();
}

#[test]
fn testConstruct() {
    let handler = ErrorHandler::register(None, true);
    handler.throw_at(3, true);
    assert_eq!(
        3 | E_RECOVERABLE_ERROR | E_USER_ERROR,
        handler.throw_at(0, false)
    );
    tear_down();
}

fn entry(r#type: i64, logger: Option<&Logger>, level: LogLevel) -> LoggerEntry {
    LoggerEntry {
        r#type,
        logger: logger.cloned(),
        level,
    }
}

#[test]
fn testDefaultLogger() {
    let logger: Logger = Arc::new(NullLogger);
    let handler = ErrorHandler::register(None, true);

    handler
        .set_default_logger(&logger, Levels::Mask(E_NOTICE), false)
        .unwrap();
    handler
        .set_default_logger(
            &logger,
            Levels::Map(vec![(E_USER_NOTICE, LogLevel::Critical)]),
            false,
        )
        .unwrap();

    let loggers = vec![
        entry(E_DEPRECATED, None, LogLevel::Info),
        entry(E_USER_DEPRECATED, None, LogLevel::Info),
        entry(E_NOTICE, Some(&logger), LogLevel::Error),
        entry(E_USER_NOTICE, Some(&logger), LogLevel::Critical),
        entry(E_WARNING, None, LogLevel::Error),
        entry(E_USER_WARNING, None, LogLevel::Error),
        entry(E_COMPILE_WARNING, None, LogLevel::Error),
        entry(E_CORE_WARNING, None, LogLevel::Error),
        entry(E_USER_ERROR, None, LogLevel::Critical),
        entry(E_RECOVERABLE_ERROR, None, LogLevel::Critical),
        entry(E_COMPILE_ERROR, None, LogLevel::Critical),
        entry(E_PARSE, None, LogLevel::Critical),
        entry(E_ERROR, None, LogLevel::Critical),
        entry(E_CORE_ERROR, None, LogLevel::Critical),
    ];

    assert_eq!(loggers, handler.set_loggers(Vec::new()).unwrap());
    tear_down();
}

#[test]
fn testHandleError() {
    let handler = ErrorHandler::register(None, true);
    handler.throw_at(0, true);
    assert!(!handler.handle_error(0, b"foo", b"foo.php", 12).unwrap());

    engine::restore_error_handler();
    engine::restore_exception_handler();

    let handler = ErrorHandler::register(None, true);
    handler.throw_at(3, true);
    assert!(!handler.handle_error(4, b"foo", b"foo.php", 12).unwrap());

    engine::restore_error_handler();
    engine::restore_exception_handler();

    let handler = ErrorHandler::register(None, true);
    handler.throw_at(3, true);
    if let Err(e) = handler.handle_error(4, b"foo", b"foo.php", 12) {
        assert_eq!(b"Parse Error: foo".as_slice(), e.message.as_bytes());
        assert_eq!(4, error::severity(&e));
        assert_eq!(b"foo.php".as_slice(), error::file(&e).as_bytes());
        assert_eq!(12, error::line(&e));
    }

    engine::restore_error_handler();
    engine::restore_exception_handler();

    let handler = ErrorHandler::register(None, true);
    handler.throw_at(E_USER_DEPRECATED, true);
    assert!(
        !handler
            .handle_error(E_USER_DEPRECATED, b"foo", b"foo.php", 12)
            .unwrap()
    );

    engine::restore_error_handler();
    engine::restore_exception_handler();

    let handler = ErrorHandler::register(None, true);
    handler.throw_at(E_DEPRECATED, true);
    assert!(
        !handler
            .handle_error(E_DEPRECATED, b"foo", b"foo.php", 12)
            .unwrap()
    );

    engine::restore_error_handler();
    engine::restore_exception_handler();

    let mock = MockLogger::new(|log_level, message, context| {
        assert_eq!(LogLevel::Info, log_level);
        assert_eq!("User Deprecated: foo", message);
        let exception = context_thrown(context);
        assert_eq!("ErrorException", exception.class);
        assert_eq!(
            b"User Deprecated: foo".as_slice(),
            exception.message.as_bytes()
        );
        assert_eq!(E_USER_DEPRECATED, error::severity(exception));
    });

    let handler = ErrorHandler::register(None, true);
    handler
        .set_default_logger(&logger(&mock), Levels::Mask(E_USER_DEPRECATED), false)
        .unwrap();
    assert!(
        handler
            .handle_error(E_USER_DEPRECATED, b"foo", b"foo.php", 12)
            .unwrap()
    );
    assert_eq!(1, mock.calls());

    engine::restore_error_handler();
    engine::restore_exception_handler();

    let line = Arc::new(Mutex::new(0_i64));
    let expected_line = Arc::clone(&line);
    let mock = MockLogger::new(move |_, message, context| {
        let exception = context_exception(context)
            .downcast_ref::<SilencedErrorContext>()
            .expect("a SilencedErrorContext");

        assert_eq!("Warning: Undefined variable $undefVar", message);
        assert_eq!(E_WARNING, exception.get_severity());

        assert_eq!(file!().as_bytes(), exception.get_file().as_bytes());
        assert_eq!(
            *expected_line.lock().unwrap_or_else(PoisonError::into_inner),
            exception.get_line()
        );
        assert!(!exception.get_trace().is_empty());
        assert_eq!(1, exception.count());
    });

    let handler = ErrorHandler::register(None, true);
    handler
        .set_default_logger(&logger(&mock), Levels::Mask(E_WARNING), false)
        .unwrap();
    handler.scream_at(E_WARNING, false);
    *line.lock().unwrap() = i64::from(line!()) + 1;
    engine::silence(|| engine::warning("Undefined variable $undefVar")).unwrap();
    assert_eq!(1, mock.calls());
    tear_down();
}

#[test]
fn testHandleErrorWithAnonymousClass() {
    let anonymous_class = "stdClass@anonymous\0/app/tests/ErrorHandlerTest.php:388$0";
    engine::declare_class(ClassEntry::class(anonymous_class).extends("stdClass"));

    let _handler = ErrorHandler::register(None, true);
    let e = engine::trigger_error(&format!("foo {anonymous_class} bar"), E_USER_WARNING)
        .expect_err("Exception expected.");

    assert_eq!(
        b"User Warning: foo stdClass@anonymous bar".as_slice(),
        e.message.as_bytes()
    );
    tear_down();
}

#[test]
fn testHandleDeprecation() {
    let mock = MockLogger::new(|level, _, context| {
        assert_eq!(LogLevel::Info, level);
        let exception = context_thrown(context);
        assert_eq!("ErrorException", exception.class);
        assert_eq!(
            b"User Deprecated: Foo deprecation".as_slice(),
            exception.message.as_bytes()
        );
    });

    let handler = ErrorHandler::new(None, false);
    handler
        .set_default_logger(&logger(&mock), Levels::Mask(E_ALL), false)
        .unwrap();
    engine::silence(|| {
        handler.handle_error(
            E_USER_DEPRECATED,
            b"Foo deprecation",
            file!().as_bytes(),
            i64::from(line!()),
        )
    })
    .unwrap();
    assert_eq!(1, mock.calls());
    tear_down();
}

#[test]
fn testHandleErrorDoesNotLogAPlaceholderForTheException() {
    let mock = MockLogger::new(|_, message, context| {
        assert_eq!("Warning: Undefined array key \"{ exception }\"", message);
        let exception = context_thrown(context);
        assert_eq!("ErrorException", exception.class);
        assert_eq!(
            b"Warning: Undefined array key \"{exception}\"".as_slice(),
            exception.message.as_bytes()
        );
    });

    let handler = ErrorHandler::new(None, false);
    handler
        .set_default_logger(&logger(&mock), Levels::Mask(E_ALL), false)
        .unwrap();
    handler.throw_at(0, true);
    handler
        .handle_error(
            E_WARNING,
            b"Undefined array key \"{exception}\"",
            file!().as_bytes(),
            i64::from(line!()),
        )
        .unwrap();
    assert_eq!(1, mock.calls());
    tear_down();
}

#[test]
fn testHandleExceptionDoesNotLogAPlaceholderForTheException() {
    let mock = MockLogger::new(|_, message, context| {
        assert_eq!("Uncaught Exception: Invalid \"{ exception }\".", message);
        assert_eq!(
            b"Invalid \"{exception}\".".as_slice(),
            context_thrown(context).message.as_bytes()
        );
    });

    let handler = ErrorHandler::new(None, false);
    handler
        .set_default_logger(&logger(&mock), Levels::Mask(E_ERROR), false)
        .unwrap();
    handler.set_exception_handler(Some(ExceptionHandler::Callable(
        ExceptionCallable::closure(Arc::new(|_| Ok(()))),
    )));
    handler
        .handle_exception(Thrown::new(
            "RuntimeException",
            "Invalid \"{exception}\".",
            0,
        ))
        .unwrap();

    assert_eq!(1, mock.calls());
    tear_down();
}

/// `handleExceptionProvider()`: the exceptions of anonymous classes are
/// declared under PHP's names for them.
fn handle_exception_case(case: &str) -> (&'static str, Thrown, Option<&'static str>) {
    let anonymous_runtime = "RuntimeException@anonymous\0/app/tests/ErrorHandlerTest.php:468$0";
    let anonymous_std = "stdClass@anonymous\0/app/tests/ErrorHandlerTest.php:470$1";
    engine::declare_class(ClassEntry::class(anonymous_runtime).extends("RuntimeException"));
    engine::declare_class(ClassEntry::class(anonymous_std).extends("stdClass"));
    match case {
        "exception" => (
            "Uncaught Exception: foo",
            Thrown::new("Exception", "foo", 0),
            None,
        ),
        "anonymous_exception" => (
            "Uncaught Exception: foo",
            Thrown::new(anonymous_runtime, "foo", 0),
            None,
        ),
        "anonymous_class_in_message" => (
            "Uncaught Exception: foo stdClass@anonymous bar",
            Thrown::new("RuntimeException", format!("foo {anonymous_std} bar"), 0),
            None,
        ),
        "error" => ("Uncaught Error: bar", Thrown::new("Error", "bar", 0), None),
        "error_exception" => (
            "Uncaught ccc",
            Thrown::new("ErrorException", "ccc", 0),
            None,
        ),
        _ => (
            "Uncaught Error: Class \"App\\Controller\\ClassDoesNotExist\" not found",
            Thrown::new(
                "Error",
                "Class \"App\\Controller\\ClassDoesNotExist\" not found",
                0,
            ),
            Some(
                "Attempted to load class \"ClassDoesNotExist\" from namespace \"App\\Controller\".\nDid you forget a \"use\" statement for another namespace?",
            ),
        ),
    }
}

#[rstest]
#[case::exception("exception")]
#[case::anonymous_exception("anonymous_exception")]
#[case::anonymous_class_in_message("anonymous_class_in_message")]
#[case::error("error")]
#[case::error_exception("error_exception")]
#[case::class_not_found("class_not_found")]
fn testHandleException(#[case] case: &str) {
    let (expected_message, exception, enhanced_message) = handle_exception_case(case);
    let handler = ErrorHandler::register(None, true);

    let expected_class = exception.class.clone();
    let mock = MockLogger::new(move |level, message, context| {
        assert_eq!(LogLevel::Critical, level);
        assert_eq!(expected_message, message);
        assert!(error::instance_of(context_thrown(context), &expected_class));
    });

    handler
        .set_default_logger(&logger(&mock), Levels::Mask(E_ERROR), false)
        .unwrap();
    handler.set_exception_handler(None);

    let expected = enhanced_message.map_or_else(
        || exception.message.as_bytes().to_vec(),
        |m| m.as_bytes().to_vec(),
    );
    let e = handler
        .handle_exception(exception.clone())
        .expect_err("Exception expected");
    assert!(error::instance_of(&e, &exception.class));
    assert_eq!(expected.as_slice(), e.message.as_bytes());

    let class = exception.class.clone();
    let seen = expected;
    handler.set_exception_handler(Some(ExceptionHandler::Callable(
        ExceptionCallable::closure(Arc::new(move |e| {
            assert!(error::instance_of(&e, &class));
            assert_eq!(seen.as_slice(), e.message.as_bytes());
            Ok(())
        })),
    )));

    handler.handle_exception(exception).unwrap();
    assert_eq!(2, mock.calls());
    tear_down();
}

#[test]
fn testBootstrappingLogger() {
    let boot_logger = Arc::new(BufferingLogger::new());
    let handler = ErrorHandler::new(Some(Arc::clone(&boot_logger)), false);
    let boot: Logger = Arc::clone(&boot_logger) as Logger;

    let loggers = vec![
        entry(E_DEPRECATED, Some(&boot), LogLevel::Info),
        entry(E_USER_DEPRECATED, Some(&boot), LogLevel::Info),
        entry(E_NOTICE, Some(&boot), LogLevel::Error),
        entry(E_USER_NOTICE, Some(&boot), LogLevel::Error),
        entry(E_WARNING, Some(&boot), LogLevel::Error),
        entry(E_USER_WARNING, Some(&boot), LogLevel::Error),
        entry(E_COMPILE_WARNING, Some(&boot), LogLevel::Error),
        entry(E_CORE_WARNING, Some(&boot), LogLevel::Error),
        entry(E_USER_ERROR, Some(&boot), LogLevel::Critical),
        entry(E_RECOVERABLE_ERROR, Some(&boot), LogLevel::Critical),
        entry(E_COMPILE_ERROR, Some(&boot), LogLevel::Critical),
        entry(E_PARSE, Some(&boot), LogLevel::Critical),
        entry(E_ERROR, Some(&boot), LogLevel::Critical),
        entry(E_CORE_ERROR, Some(&boot), LogLevel::Critical),
    ];

    assert_eq!(loggers, handler.set_loggers(Vec::new()).unwrap());

    handler
        .handle_error(E_DEPRECATED, b"Foo message", file!().as_bytes(), 123)
        .unwrap();

    let logs = boot_logger.clean_logs();

    assert_eq!(1, logs.len());
    let (level, message, context) = &logs[0];
    assert_eq!(LogLevel::Info, *level);
    assert_eq!("Deprecated: Foo message", message);
    let exception = context_thrown(context).clone();
    assert_eq!("ErrorException", exception.class);
    assert_eq!(
        b"Deprecated: Foo message".as_slice(),
        exception.message.as_bytes()
    );
    assert_eq!(file!().as_bytes(), error::file(&exception).as_bytes());
    assert_eq!(123, error::line(&exception));
    assert_eq!(E_DEPRECATED, error::severity(&exception));

    boot_logger.log(LogLevel::Warning, "Foo message", context.clone());

    let expected_context = context.clone();
    let mock_logger = MockLogger::new(move |level, message, context| {
        assert_eq!(LogLevel::Warning, level);
        assert_eq!("Foo message", message);
        assert_eq!(&expected_context, context);
    });

    handler
        .set_loggers(vec![(
            E_DEPRECATED,
            LoggerSpec {
                logger: Some(logger(&mock_logger)),
                level: Some(LogLevel::Warning),
            },
        )])
        .unwrap();
    assert_eq!(1, mock_logger.calls());
    tear_down();
}

#[test]
fn testSettingLoggerWhenExceptionIsBuffered() {
    let boot_logger = Arc::new(BufferingLogger::new());
    let handler = ErrorHandler::new(Some(boot_logger), false);

    let exception = Thrown::new("Exception", "Foo message", 0);

    let expected = exception.clone();
    let mock_logger = MockLogger::new(move |level, message, context| {
        assert_eq!(LogLevel::Critical, level);
        assert_eq!("Uncaught Exception: Foo message", message);
        assert_eq!(&expected, context_thrown(context));
    });

    let h = Arc::clone(&handler);
    let mock: Logger = logger(&mock_logger);
    handler.set_exception_handler(Some(ExceptionHandler::Callable(
        ExceptionCallable::closure(Arc::new(move |_| {
            h.set_default_logger(&mock, Levels::Mask(E_ALL), false)
        })),
    )));

    handler.handle_exception(exception).unwrap();
    assert_eq!(1, mock_logger.calls());
    tear_down();
}

#[test]
fn testHandleFatalError() {
    let handler = ErrorHandler::register(None, true);

    let error = error_array(E_PARSE, "foo", "bar", 123);

    let mock = MockLogger::new(|_, message, context| {
        assert_eq!("Fatal Parse Error: foo", message);
        assert!(error::instance_of(context_thrown(context), FATAL_ERROR));
    });

    handler
        .set_default_logger(&logger(&mock), Levels::Mask(E_PARSE), false)
        .unwrap();
    handler.set_exception_handler(None);

    ErrorHandler::handle_fatal_error(Some(error)).unwrap();
    assert_eq!(1, mock.calls());
    tear_down();
}

#[test]
fn testHandleExceptionStopsWhenTheLoggerThrows() {
    let calls = Arc::new(Mutex::new(0));
    let counter = Arc::clone(&calls);
    let stub = MockLogger::new(move |_, _, _| {
        let mut calls = counter.lock().unwrap_or_else(PoisonError::into_inner);
        *calls += 1;
        engine::throw_from_callback(Thrown::new(
            "RuntimeException",
            format!("logger is down {calls}"),
            0,
        ));
    });

    let handler = ErrorHandler::register(None, true);
    handler
        .set_default_logger(&logger(&stub), Levels::Mask(E_ALL), false)
        .unwrap();
    handler.set_exception_handler(None);

    match handler.handle_exception(Thrown::new("RuntimeException", "boom", 0)) {
        Err(e) => {
            assert_eq!("RuntimeException", e.class);
            assert_eq!(b"logger is down 1".as_slice(), e.message.as_bytes());
        }
        Ok(()) => panic!("The exception should have been given back to the native handler."),
    }

    assert_eq!(
        1,
        *calls.lock().unwrap(),
        "The failing logger must not be called again."
    );
    tear_down();
}

#[test]
fn testHandleFatalErrorUsesBacktraceProvidedByPhp() {
    let handler = ErrorHandler::register(None, true);

    let frame = |file: &str, line: i64, function: &str, args: bool| {
        let mut frame = PhpArray::new();
        frame.insert("file", Value::from(file));
        frame.insert("line", Value::Int(line));
        frame.insert("function", Value::from(function));
        if args {
            frame.insert("args", Value::Array(PhpArray::new()));
        }
        Value::Array(frame)
    };
    let trace = PhpArray::list([
        frame("foo.php", 12, "require", false),
        frame("bar.php", 34, "doSomething", true),
    ]);

    let mut error = error_array(E_ERROR, "foo", "bar", 123);
    error.insert("trace", Value::Array(trace.clone()));

    let mock = MockLogger::new(move |_, _, context| {
        let exception = context_thrown(context);
        assert!(error::instance_of(exception, FATAL_ERROR));
        assert_eq!(trace, error::trace(exception));
    });

    handler
        .set_default_logger(&logger(&mock), Levels::Mask(E_ERROR), false)
        .unwrap();
    handler.set_exception_handler(None);

    ErrorHandler::handle_fatal_error(Some(error)).unwrap();
    assert_eq!(1, mock.calls());
    tear_down();
}

/// The three `testHandleFatalErrorCreates*` tests: a fatal error with
/// `message` becomes a `class` exception.
fn fatal_error_class(message: &str, class: &str) {
    let handler = ErrorHandler::register(None, true);

    let error = error_array(E_ERROR, message, "bar", 123);

    let (exception_handler, args) = recording_handler();
    handler.set_exception_handler(Some(exception_handler));

    ErrorHandler::handle_fatal_error(Some(error)).unwrap();

    let args = args.lock().unwrap();
    assert!(error::instance_of(&args[0], class));
    tear_down();
}

#[test]
fn testHandleFatalErrorCreatesOutOfMemoryError() {
    fatal_error_class(
        "Allowed memory size of 536870912 bytes exhausted (tried to allocate 4096 bytes)",
        error::OUT_OF_MEMORY_ERROR,
    );
}

#[test]
fn testHandleFatalErrorCreatesOutOfMemoryErrorForOutOfMemoryMessage() {
    fatal_error_class(
        "Out of memory (allocated 536870912) (tried to allocate 4096 bytes)",
        error::OUT_OF_MEMORY_ERROR,
    );
}

#[test]
fn testHandleFatalErrorCreatesMaxExecutionTimeError() {
    fatal_error_class(
        "Maximum execution time of 30 seconds exceeded",
        error::MAX_EXECUTION_TIME_ERROR,
    );
}

#[test]
fn testHandleErrorException() {
    let exception = Thrown::new(
        "Error",
        "Class 'IReallyReallyDoNotExistAnywhereInTheRepositoryISwear' not found",
        0,
    );

    let handler = ErrorHandler::new(None, false);
    let (exception_handler, args) = recording_handler();
    handler.set_exception_handler(Some(exception_handler));

    handler.handle_exception(exception).unwrap();

    let args = args.lock().unwrap();
    assert!(error::instance_of(&args[0], CLASS_NOT_FOUND_ERROR));
    assert!(args[0].message.as_bytes().starts_with(
        b"Attempted to load class \"IReallyReallyDoNotExistAnywhereInTheRepositoryISwear\" from the global namespace.\nDid you forget a \"use\" statement"
    ));
    tear_down();
}

#[test]
fn testCustomExceptionHandler() {
    let handler = ErrorHandler::new(None, false);
    let h = Arc::clone(&handler);
    handler.set_exception_handler(Some(ExceptionHandler::Callable(
        ExceptionCallable::closure(Arc::new(move |e| {
            h.set_exception_handler(None);
            h.handle_exception(e)
        })),
    )));

    let e = handler
        .handle_exception(Thrown::new("Exception", "", 0))
        .expect_err("an \\Exception");
    assert!(error::instance_of(&e, "Exception"));
    tear_down();
}

/// `handleExceptionWithErrorLog()`: what the handler output and what it
/// wrote to the `error_log` file.
fn handle_exception_with_error_log(
    handler: &Arc<ErrorHandler>,
    exception: Thrown,
    log_errors: bool,
) -> (String, String) {
    let dir = std::env::temp_dir().join(format!("error_log_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let error_log = dir.join(format!("{:?}", std::thread::current().id()).replace(['(', ')'], ""));
    std::fs::write(&error_log, b"").unwrap();
    let prev_error_log = engine::set_error_log_setting(error_log.to_str().unwrap().as_bytes());
    let prev_log_errors = engine::set_log_errors(log_errors);

    with_output(|o| o.calls.clear());
    let _ = handler.handle_exception(exception);
    let output: Vec<u8> = with_output(|o| {
        o.calls
            .drain(..)
            .filter_map(|call| match call {
                OutputCall::Echo(text) => Some(text.as_bytes().to_vec()),
                _ => None,
            })
            .flatten()
            .collect()
    });
    let log = std::fs::read_to_string(&error_log).unwrap();

    engine::set_error_log_setting(prev_error_log.as_bytes());
    engine::set_log_errors(prev_log_errors);
    std::fs::remove_file(&error_log).unwrap();

    (String::from_utf8_lossy(&output).into_owned(), log)
}

#[test]
fn testRenderException() {
    let handler = ErrorHandler::new(None, false);
    handler.set_exception_handler(Some(ExceptionHandler::Render));

    let exception = thrown_at("RuntimeException", "Class Foo not found", file!(), line!());
    let (response, error_log) = handle_exception_with_error_log(&handler, exception.clone(), true);

    assert!(response.contains("Class Foo not found"));
    assert!(error_log.contains(&format!(
        "PHP Fatal error:  Uncaught RuntimeException: Class Foo not found in {}:{}",
        file!(),
        error::line(&exception)
    )));
    assert!(error_log.contains(&format!(
        "\n  thrown in {} on line {}",
        file!(),
        error::line(&exception)
    )));
    tear_down();
}

/// The two `testRenderExceptionWith*Error` tests: the rendered page has
/// the fatal error's message.
fn render_fatal_error(class: &str, message: &str) {
    let handler = ErrorHandler::new(None, false);
    handler.set_exception_handler(Some(ExceptionHandler::Render));

    let error = error_array(E_ERROR, message, "foo.php", 1);

    with_output(|o| o.calls.clear());
    handler
        .handle_exception(error::fatal_error(class, b"", 0, error, true, None))
        .unwrap();
    let response: Vec<u8> = with_output(|o| {
        o.calls
            .drain(..)
            .filter_map(|call| match call {
                OutputCall::Echo(text) => Some(text.as_bytes().to_vec()),
                _ => None,
            })
            .flatten()
            .collect()
    });

    assert!(String::from_utf8_lossy(&response).contains(message));
    tear_down();
}

#[test]
fn testRenderExceptionWithOutOfMemoryError() {
    render_fatal_error(
        error::OUT_OF_MEMORY_ERROR,
        "Allowed memory size of 536870912 bytes exhausted",
    );
}

#[test]
fn testRenderExceptionWithMaxExecutionTimeError() {
    render_fatal_error(
        error::MAX_EXECUTION_TIME_ERROR,
        "Maximum execution time of 30 seconds exceeded",
    );
}

#[rstest]
fn testErrorHandlerWhenLogging(
    #[values(false, true)] previous_handler_was_defined: bool,
    #[values(false, true)] logger_sets_another_handler: bool,
    #[values(false, true)] next_handler_is_defined: bool,
) {
    if previous_handler_was_defined {
        engine::set_error_handler(Some(ErrorCallable::function("count")), E_ALL);
    }

    let setting_logger = Arc::new(LoggerThatSetAnErrorHandler::default());
    let logger: Logger = if logger_sets_another_handler {
        Arc::clone(&setting_logger) as Logger
    } else {
        Arc::new(NullLogger)
    };

    let handler = ErrorHandler::register(None, true);
    handler
        .set_default_logger(&logger, Levels::Mask(E_ALL), false)
        .unwrap();

    let expected = if next_handler_is_defined {
        ErrorHandlerThatUsesThePreviousOne::register()
    } else {
        handler.handle_error_callable()
    };

    engine::silence(|| engine::trigger_error("foo", E_USER_DEPRECATED)).unwrap();
    engine::silence(|| engine::trigger_error("bar", E_USER_DEPRECATED)).unwrap();

    assert_eq!(
        Some(expected),
        engine::set_error_handler(Some(ErrorCallable::function("var_dump")), E_ALL)
    );

    if logger_sets_another_handler {
        assert_eq!(2, setting_logger.clean_logs().len());
    }

    engine::restore_error_handler();
    tear_down();
}

#[test]
fn testHandleExceptionDoesNotLogWhenACustomHandlerIsSet() {
    let handler = ErrorHandler::new(None, false);
    handler.set_exception_handler(Some(ExceptionHandler::Callable(
        ExceptionCallable::closure(Arc::new(|_| Ok(()))),
    )));

    let (_, error_log) =
        handle_exception_with_error_log(&handler, Thrown::new("RuntimeException", "foo", 0), true);

    assert_eq!("", error_log);
    tear_down();
}

#[test]
fn testRenderExceptionDoesNotLogWhenACustomHandlerThrew() {
    let handler = ErrorHandler::new(None, false);
    handler.set_exception_handler(Some(ExceptionHandler::Callable(
        ExceptionCallable::closure(Arc::new(|_| Err(Thrown::new("RuntimeException", "bar", 0)))),
    )));

    let (response, error_log) =
        handle_exception_with_error_log(&handler, Thrown::new("RuntimeException", "foo", 0), true);

    assert!(response.contains("bar"));
    assert_eq!("", error_log);
    tear_down();
}

#[test]
fn testRenderExceptionDoesNotLogOnceACustomHandlerRan() {
    let handler = ErrorHandler::new(None, false);
    handler.set_exception_handler(Some(ExceptionHandler::Callable(
        ExceptionCallable::closure(Arc::new(|_| Ok(()))),
    )));
    handler
        .handle_exception(Thrown::new("RuntimeException", "foo", 0))
        .unwrap();

    let (response, error_log) =
        handle_exception_with_error_log(&handler, Thrown::new("RuntimeException", "bar", 0), true);

    assert!(response.contains("bar"));
    assert_eq!("", error_log);
    tear_down();
}

#[test]
fn testRenderExceptionDoesNotLogWhenALoggerIsSet() {
    let mock = MockLogger::new(|_, _, _| {});

    let handler = ErrorHandler::new(None, false);
    handler
        .set_default_logger(&logger(&mock), Levels::Mask(E_ALL), false)
        .unwrap();

    handler.set_exception_handler(Some(ExceptionHandler::Render));
    let (_, error_log) =
        handle_exception_with_error_log(&handler, Thrown::new("RuntimeException", "foo", 0), true);

    assert_eq!("", error_log);

    handler.set_exception_handler(Some(ExceptionHandler::Callable(
        ExceptionCallable::closure(Arc::new(Err)),
    )));
    let (_, error_log) =
        handle_exception_with_error_log(&handler, Thrown::new("RuntimeException", "foo", 0), true);

    assert_eq!("", error_log);
    assert_eq!(2, mock.calls());
    tear_down();
}

#[test]
fn testRenderExceptionDoesNotLogFatalErrors() {
    let handler = ErrorHandler::new(None, false);
    handler.set_exception_handler(Some(ExceptionHandler::Render));

    let error = error_array(E_ERROR, "foo", "bar.php", 123);

    let (_, error_log) = handle_exception_with_error_log(
        &handler,
        error::fatal_error(FATAL_ERROR, b"Error: foo", 0, error, true, None),
        true,
    );

    assert_eq!("", error_log);
    tear_down();
}

#[test]
fn testRenderExceptionDoesNotLogWhenLogErrorsIsDisabled() {
    let handler = ErrorHandler::new(None, false);
    handler.set_exception_handler(Some(ExceptionHandler::Render));

    let (_, error_log) =
        handle_exception_with_error_log(&handler, Thrown::new("RuntimeException", "foo", 0), false);

    assert_eq!("", error_log);
    tear_down();
}

#[test]
fn testRenderExceptionDoesNotLogWhenErrorReportingExcludesErrors() {
    let handler = ErrorHandler::new(None, false);
    handler.set_exception_handler(Some(ExceptionHandler::Render));

    let error_reporting = engine::set_error_reporting(E_ALL & !E_ERROR);

    let (_, error_log) =
        handle_exception_with_error_log(&handler, Thrown::new("RuntimeException", "foo", 0), true);
    engine::set_error_reporting(error_reporting);

    assert_eq!("", error_log);
    tear_down();
}

#[test]
fn testRenderExceptionSendsOneHeaderLinePerValue() {
    let handler = ErrorHandler::new(None, false);
    handler.set_exception_handler(Some(ExceptionHandler::Render));
    // new HttpException(405, 'foo', null, ['Allow' => 'GET', 'Vary' => ['Accept', 'Origin']])
    let exception = Thrown::new(
        "Symfony\\Component\\HttpKernel\\Exception\\HttpException",
        "foo",
        0,
    )
    .with_property("statusCode", Value::Int(405))
    .with_property(
        "headers",
        Value::Array(php_array!["Allow" => "GET", "Vary" => php_array!["Accept", "Origin"]]),
    );

    with_output(|o| o.calls.clear());
    let prev_log_errors = engine::set_log_errors(false);
    handler.handle_exception(exception).unwrap();
    engine::set_log_errors(prev_log_errors);

    let headers: Vec<(Vec<u8>, bool)> = with_output(|o| {
        o.calls
            .drain(..)
            .filter_map(|call| match call {
                OutputCall::Header { line, replace, .. } => {
                    Some((line.as_bytes().to_vec(), replace))
                }
                _ => None,
            })
            .collect()
    });
    assert_eq!(
        vec![
            (b"Allow: GET".to_vec(), false),
            (b"Vary: Accept".to_vec(), false),
            (b"Vary: Origin".to_vec(), false),
        ],
        headers
    );
    tear_down();
}
