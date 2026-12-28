//! Port of ErrorHandlerConfiguratorTest.php.
//!
//! Upstream: symfony/http-kernel Tests/Debug/ErrorHandlerConfiguratorTest.php

use std::any::Any;
use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_rustfony_http_kernel::debug::error_handler_configurator::{
    ConfigurableErrorHandler, ErrorHandlerConfigurator,
};
use psr_log::{LogLevel, NullLogger};
use rstest::rstest;
use symfony_error_handler::buffering_logger::BufferingLogger;
use symfony_error_handler::engine::{
    E_ALL, E_DEPRECATED, E_ERROR, E_NOTICE, E_USER_DEPRECATED, E_USER_NOTICE, E_USER_WARNING,
    E_WARNING,
};
use symfony_error_handler::error_handler::{
    ErrorHandler, Levels, Logger, LoggerEntry, LoggerSpec, same_logger,
};

const FILE: &[u8] = file!().as_bytes();

fn null_logger() -> Logger {
    Arc::new(NullLogger)
}

fn entry(loggers: &[LoggerEntry], r#type: i64) -> &LoggerEntry {
    loggers
        .iter()
        .find(|e| e.r#type == r#type)
        .expect("a logger entry for the type")
}

#[test]
fn testConfigure() {
    let logger = null_logger();
    let configurator = ErrorHandlerConfigurator::with_logger(Some(Arc::clone(&logger)));
    let handler = ErrorHandler::new(None, false);

    configurator.configure(&handler).unwrap();

    let loggers = handler.set_loggers(Vec::new()).unwrap();

    let deprecated = entry(&loggers, E_DEPRECATED);
    assert!(
        same_logger(deprecated.logger.as_ref(), Some(&logger))
            && deprecated.level == LogLevel::Info
    );
}

fn first_message(logger: &BufferingLogger) -> Option<String> {
    logger
        .clean_logs()
        .into_iter()
        .next()
        .map(|(_, message, _)| message)
}

#[test]
fn testConfigureReplacesTheLoggersOfAPreviousConfigurator() {
    let bootstrapping_logger = Arc::new(BufferingLogger::new());
    let handler = ErrorHandler::new(Some(Arc::clone(&bootstrapping_logger)), false);
    handler
        .handle_error(E_USER_DEPRECATED, b"Before boot", FILE, i64::from(line!()))
        .unwrap();

    let first_logger = Arc::new(BufferingLogger::new());
    let first_deprecation_logger = Arc::new(BufferingLogger::new());
    ErrorHandlerConfigurator::new(
        Some(Arc::clone(&first_logger) as Logger),
        Some(Levels::Mask(E_ALL)),
        Some(0),
        true,
        true,
        Some(Arc::clone(&first_deprecation_logger) as Logger),
    )
    .configure(&handler)
    .unwrap();

    assert_eq!(0, bootstrapping_logger.clean_logs().len());
    assert_eq!(
        Some("User Deprecated: Before boot".to_owned()),
        first_message(&first_deprecation_logger)
    );

    let second_logger = Arc::new(BufferingLogger::new());
    let second_deprecation_logger = Arc::new(BufferingLogger::new());
    ErrorHandlerConfigurator::new(
        Some(Arc::clone(&second_logger) as Logger),
        Some(Levels::Mask(E_ALL)),
        Some(0),
        true,
        true,
        Some(Arc::clone(&second_deprecation_logger) as Logger),
    )
    .configure(&handler)
    .unwrap();

    handler
        .handle_error(E_USER_WARNING, b"Foo", FILE, i64::from(line!()))
        .unwrap();
    handler
        .handle_error(E_USER_DEPRECATED, b"Bar", FILE, i64::from(line!()))
        .unwrap();

    assert_eq!(0, first_logger.clean_logs().len());
    assert_eq!(0, first_deprecation_logger.clean_logs().len());
    assert_eq!(
        Some("User Warning: Foo".to_owned()),
        first_message(&second_logger)
    );
    assert_eq!(
        Some("User Deprecated: Bar".to_owned()),
        first_message(&second_deprecation_logger)
    );
}

#[test]
fn testConfigureKeepsTheLoggersSetOnTheHandler() {
    let app_logger = null_logger();
    let handler = ErrorHandler::new(None, false);
    handler
        .set_loggers(vec![(
            E_NOTICE,
            LoggerSpec {
                logger: Some(Arc::clone(&app_logger)),
                level: Some(LogLevel::Error),
            },
        )])
        .unwrap();

    ErrorHandlerConfigurator::with_logger(Some(null_logger()))
        .configure(&handler)
        .unwrap();

    let other_app_logger = null_logger();
    handler
        .set_loggers(vec![(
            E_USER_NOTICE,
            LoggerSpec {
                logger: Some(Arc::clone(&other_app_logger)),
                level: Some(LogLevel::Error),
            },
        )])
        .unwrap();

    let logger = null_logger();
    ErrorHandlerConfigurator::with_logger(Some(Arc::clone(&logger)))
        .configure(&handler)
        .unwrap();

    let loggers = handler.set_loggers(Vec::new()).unwrap();

    let notice = entry(&loggers, E_NOTICE);
    assert!(
        same_logger(notice.logger.as_ref(), Some(&app_logger)) && notice.level == LogLevel::Error
    );
    let user_notice = entry(&loggers, E_USER_NOTICE);
    assert!(
        same_logger(user_notice.logger.as_ref(), Some(&other_app_logger))
            && user_notice.level == LogLevel::Error
    );
    assert!(same_logger(
        entry(&loggers, E_WARNING).logger.as_ref(),
        Some(&logger)
    ));
}

/// `$this->createMock(ErrorHandler::class)`: records `setDefaultLogger()`;
/// the other methods return `null` (`setLoggers()`: nothing).
#[derive(Default)]
struct MockHandler {
    calls: Mutex<Vec<(Logger, Levels)>>,
}

impl ConfigurableErrorHandler for MockHandler {
    fn set_default_logger(&self, logger: &Logger, levels: Levels) -> Result<(), Thrown> {
        self.calls
            .lock()
            .unwrap()
            .push((Arc::clone(logger), levels));
        Ok(())
    }

    fn set_loggers(&self, _loggers: Vec<(i64, LoggerSpec)>) -> Result<Vec<LoggerEntry>, Thrown> {
        Ok(Vec::new())
    }

    fn scream_at(&self, _levels: i64) {}

    fn scope_at(&self, _levels: i64, _replace: bool) {}

    fn throw_at(&self, _levels: i64) {}

    fn weak_key(&self) -> Option<Weak<dyn Any + Send + Sync>> {
        None
    }
}

fn map(levels: &[(i64, LogLevel)]) -> Levels {
    Levels::Map(levels.to_vec())
}

#[rstest]
#[case::none_0(false, false, Levels::Mask(0), None, None)]
#[case::none_all(false, false, Levels::Mask(E_ALL), None, None)]
#[case::none_empty(false, false, map(&[]), None, None)]
#[case::none_map(false, false, map(&[(E_WARNING, LogLevel::Warning), (E_USER_DEPRECATED, LogLevel::Notice)]), None, None)]
#[case::logger_all(true, false, Levels::Mask(E_ALL), Some(Levels::Mask(E_ALL)), None)]
#[case::logger_deprecated(
    true,
    false,
    Levels::Mask(E_DEPRECATED),
    Some(Levels::Mask(E_DEPRECATED)),
    None
)]
#[case::logger_empty(true, false, map(&[]), None, None)]
#[case::logger_map(
    true,
    false,
    map(&[(E_WARNING, LogLevel::Warning), (E_DEPRECATED, LogLevel::Notice)]),
    Some(map(&[(E_WARNING, LogLevel::Warning), (E_DEPRECATED, LogLevel::Notice)])),
    None
)]
#[case::deprecation_0(false, true, Levels::Mask(0), None, None)]
#[case::deprecation_all(false, true, Levels::Mask(E_ALL), None, Some(Levels::Mask(E_DEPRECATED | E_USER_DEPRECATED)))]
#[case::deprecation_error(false, true, Levels::Mask(E_ERROR), None, None)]
#[case::deprecation_empty(false, true, map(&[]), None, None)]
#[case::deprecation_map(
    false,
    true,
    map(&[(E_ERROR, LogLevel::Error), (E_DEPRECATED, LogLevel::Debug)]),
    None,
    Some(map(&[(E_DEPRECATED, LogLevel::Debug)]))
)]
#[case::both_0(true, true, Levels::Mask(0), None, None)]
#[case::both_all(
    true,
    true,
    Levels::Mask(E_ALL),
    Some(Levels::Mask(E_ALL & !(E_DEPRECATED | E_USER_DEPRECATED))),
    Some(Levels::Mask(E_DEPRECATED | E_USER_DEPRECATED))
)]
#[case::both_error(true, true, Levels::Mask(E_ERROR), Some(Levels::Mask(E_ERROR)), None)]
#[case::both_user_deprecated(
    true,
    true,
    Levels::Mask(E_USER_DEPRECATED),
    None,
    Some(Levels::Mask(E_USER_DEPRECATED))
)]
#[case::both_map(
    true,
    true,
    map(&[(E_ERROR, LogLevel::Error), (E_DEPRECATED, LogLevel::Debug)]),
    Some(map(&[(E_ERROR, LogLevel::Error)])),
    Some(map(&[(E_DEPRECATED, LogLevel::Debug)]))
)]
#[case::both_alert(true, true, map(&[(E_ERROR, LogLevel::Alert)]), Some(map(&[(E_ERROR, LogLevel::Alert)])), None)]
#[case::both_notice(
    true,
    true,
    map(&[(E_USER_DEPRECATED, LogLevel::Notice)]),
    None,
    Some(map(&[(E_USER_DEPRECATED, LogLevel::Notice)]))
)]
fn testLevelsAssignedToLoggers(
    #[case] has_logger: bool,
    #[case] has_deprecation_logger: bool,
    #[case] levels: Levels,
    #[case] expected_logger_levels: Option<Levels>,
    #[case] expected_deprecation_logger_levels: Option<Levels>,
) {
    let handler = MockHandler::default();

    let mut expected_calls = Vec::new();
    let deprecation_logger = has_deprecation_logger.then(null_logger);
    if let (Some(logger), Some(levels)) = (&deprecation_logger, expected_deprecation_logger_levels)
    {
        expected_calls.push((Arc::clone(logger), levels));
    }
    let logger = has_logger.then(null_logger);
    if let (Some(logger), Some(levels)) = (&logger, expected_logger_levels) {
        expected_calls.push((Arc::clone(logger), levels));
    }

    let configurator =
        ErrorHandlerConfigurator::new(logger, Some(levels), None, true, true, deprecation_logger);

    configurator.configure(&handler).unwrap();

    let calls = handler.calls.lock().unwrap();
    assert!(
        calls.len() == expected_calls.len()
            && calls
                .iter()
                .zip(&expected_calls)
                .all(
                    |((l, levels), (el, elevels))| same_logger(Some(l), Some(el))
                        && levels == elevels
                ),
        "{:?}",
        calls.iter().map(|(_, levels)| levels).collect::<Vec<_>>()
    );
}
