//! http-kernel's `DebugLoggerConfigurator` with this bridge's
//! `DebugProcessor`, as `FrameworkBundle` wires them
//! (`debug.debug_logger_configurator`): the processor goes onto a Monolog
//! logger only when enabled (by default outside the CLI), and
//! `getDebugLogger()` finds it again. Upstream has no test for the class.
//!
//! Upstream: none

use std::sync::Arc;

use monolog::handler::TestHandler;
use monolog::{Level, Logger};
use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_monolog_bridge::processor::DebugProcessor;
use rstest::rstest;
use symfony_http_kernel::log::debug_logger_configurator::{
    DebugLoggerConfigurator, debug_processor,
};

/// A logger with a handler, so that its processors run.
fn logger() -> Logger {
    let logger = Logger::new("app");
    logger.push_handler(Arc::new(TestHandler::new(Level::Debug, true).unwrap()));
    logger
}

#[rstest]
#[case::enabled(Some(true), "cli", true)]
#[case::disabled(Some(false), "fpm-fcgi", false)]
#[case::default_cli(None, "cli", false)]
#[case::default_phpdbg(None, "phpdbg", false)]
#[case::default_embed(None, "embed", false)]
#[case::default_web(None, "fpm-fcgi", true)]
fn test_push_debug_logger(#[case] enable: Option<bool>, #[case] sapi: &str, #[case] pushed: bool) {
    let processor = Arc::new(DebugProcessor::new(None));
    let configurator =
        DebugLoggerConfigurator::with_sapi(debug_processor(Arc::clone(&processor)), enable, sapi);
    let logger = logger();
    configurator.push_debug_logger(&logger);
    logger
        .add_record(Level::Error, "Boom", PhpArray::new(), None)
        .unwrap();
    assert_eq!(
        (pushed, i64::from(pushed)),
        (
            DebugLoggerConfigurator::get_debug_logger(&logger).is_some(),
            processor.count_errors(None),
        )
    );
}

#[rstest]
fn test_get_debug_logger_gives_the_pushed_processor() {
    let processor = Arc::new(DebugProcessor::new(None));
    let configurator =
        DebugLoggerConfigurator::new(debug_processor(Arc::clone(&processor)), Some(true));
    let logger = logger();
    configurator.push_debug_logger(&logger);
    logger
        .add_record(Level::Warning, "Careful", PhpArray::new(), None)
        .unwrap();
    let debug_logger = DebugLoggerConfigurator::get_debug_logger(&logger).unwrap();
    assert_eq!(processor.get_logs(None), debug_logger.get_logs(None));
}

#[rstest]
fn test_get_debug_logger_without_a_debug_processor() {
    let logger = logger();
    logger.push_processor(Arc::new(monolog::processor::from_fn(Ok)));
    assert!(DebugLoggerConfigurator::get_debug_logger(&logger).is_none());
}
