//! Port of Symfony\Bridge\Monolog\Tests\Handler\FingersCrossed\HttpCodeActivationStrategyTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Handler/FingersCrossed/HttpCodeActivationStrategyTest.php

use monolog::handler::fingers_crossed::{
    ActivationStrategyInterface, ErrorLevelActivationStrategy,
};
use monolog::{Level, LogRecord};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_monolog_bridge::handler::fingers_crossed::HttpCodeActivationStrategy;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::exception::HTTP_EXCEPTION_INTERFACE;

use crate::record_factory::RecordFactory;

/// `new ErrorLevelActivationStrategy(Level::Warning)`.
fn warning_strategy() -> Box<dyn ActivationStrategyInterface> {
    Box::new(ErrorLevelActivationStrategy::new(Level::Warning).unwrap())
}

#[rstest]
#[case::testExclusionsWithoutCode(php_array!["urls" => PhpArray::new()])]
#[case::testExclusionsWithoutUrls(php_array!["code" => 404])]
fn exclusions_without_key(#[case] exclusion: PhpArray) {
    let error = HttpCodeActivationStrategy::new(
        RequestStack::default(),
        vec![exclusion],
        warning_strategy(),
    )
    .unwrap_err();

    assert_eq!("LogicException", error.class);
}

/// `new class($code) extends \RuntimeException implements
/// HttpExceptionInterface`.
#[derive(Debug)]
struct HttpException {
    status_code: i64,
}

impl PhpObject for HttpException {
    fn class(&self) -> &'static str {
        "RuntimeException@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            HTTP_EXCEPTION_INTERFACE,
            "RuntimeException",
            "Exception",
            "Throwable",
        ]
        .iter()
        .any(|name| name.eq_ignore_ascii_case(class))
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        match name {
            "getStatusCode" => Some(Ok(Value::Int(self.status_code))),
            "getHeaders" => Some(Ok(Value::Array(PhpArray::new()))),
            _ => None,
        }
    }
}

/// `RecordFactory::create(Level::Error, context: $context)`.
fn error_record(status_code: Option<i64>) -> LogRecord {
    RecordFactory {
        level: Level::Error,
        context: status_code.map_or_else(PhpArray::new, |status_code| {
            php_array!["exception" => Value::new_object(HttpException { status_code })]
        }),
        ..RecordFactory::default()
    }
    .create()
}

#[rstest]
#[case::no_exception("/test", None, true)]
#[case::code_400("/400", Some(400), true)]
#[case::code_400_a("/400/a", Some(400), false)]
#[case::code_400_b("/400/b", Some(400), false)]
#[case::code_400_c("/400/c", Some(400), true)]
#[case::code_401("/401", Some(401), true)]
#[case::code_403("/403", Some(403), false)]
#[case::code_404("/404", Some(404), false)]
#[case::code_405("/405", Some(405), false)]
#[case::code_500("/500", Some(500), true)]
fn testIsActivated(#[case] url: &str, #[case] status_code: Option<i64>, #[case] expected: bool) {
    let request_stack = RequestStack::default();
    request_stack.push(RequestHandle::new(Request::create(url).unwrap()));
    let strategy = HttpCodeActivationStrategy::new(
        request_stack,
        vec![
            php_array!["code" => 403, "urls" => PhpArray::new()],
            php_array!["code" => 404, "urls" => PhpArray::new()],
            php_array!["code" => 405, "urls" => PhpArray::new()],
            php_array!["code" => 400, "urls" => php_array!["^/400/a", "^/400/b"]],
        ],
        warning_strategy(),
    )
    .unwrap();

    assert_eq!(
        expected,
        strategy.is_handler_activated(&error_record(status_code))
    );
}
