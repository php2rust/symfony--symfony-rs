//! Port of Symfony\Bundle\WebProfilerBundle\Tests\EventListener\ProfilerLinkLogListenerTest.php.
//!
//! The logger and URL generator mocks record their calls, checked as
//! PHPUnit checks the mocks' expectations.
//!
//! Upstream: symfony/web-profiler-bundle Tests/EventListener/ProfilerLinkLogListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use psr_log::{ContextValue, LogLevel, LoggerInterface};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::event::ResponseEvent;
use symfony_routing::exception::{Class, Error};
use symfony_routing::request_context::RequestContext;
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use symfony_web_profiler_bundle::event_listener::ProfilerLinkLogListener;

use crate::support::{MAIN_REQUEST, SUB_REQUEST, event};

const URL: &str = "http://mydomain.com/_profiler/04bb3f";

/// `$this->createMock(LoggerInterface::class)`.
#[derive(Default)]
struct Logger(Mutex<Vec<String>>);

impl LoggerInterface for Logger {
    fn log(&self, level: LogLevel, message: &str, context: Vec<(String, ContextValue)>) {
        let context: Vec<String> = context
            .iter()
            .map(|(key, value)| format!("{key}={value:?}"))
            .collect();
        self.0.lock().unwrap().push(format!(
            "{} {message} {}",
            level.as_str(),
            context.join(",")
        ));
    }
}

/// `createUrlGenerator()`.
struct UrlGenerator {
    result: Result<&'static str, &'static str>,
    calls: AtomicUsize,
    context: RequestContext,
}

impl UrlGenerator {
    fn new(result: Result<&'static str, &'static str>) -> Arc<Self> {
        Arc::new(Self {
            result,
            calls: AtomicUsize::new(0),
            context: RequestContext::default(),
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl UrlGeneratorInterface for UrlGenerator {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        assert_eq!(b"_profiler", name);
        assert_eq!(php_array!["token" => Value::from("04bb3f")], parameters);
        assert_eq!(ReferenceType::AbsoluteUrl, reference_type);
        self.result
            .map(PhpString::from)
            .map_err(|message| Error::new(Class::RouteNotFound, message))
    }

    fn set_context(&mut self, context: RequestContext) {
        self.context = context;
    }

    fn context(&self) -> &RequestContext {
        &self.context
    }
}

/// `createEvent($headers, $requestType)`.
fn create_event(token: Option<&str>, request_type: i64) -> ResponseEvent {
    let mut response =
        Response::new(Some("I love Symfony"), 200, ResponseHeaderBag::empty()).unwrap();
    if let Some(token) = token {
        response
            .headers_mut()
            .set(b"X-Debug-Token", token, true)
            .unwrap();
    }
    event(Request::default(), request_type, response)
}

#[test]
fn testProfilerLinkLog() {
    let logger = Arc::new(Logger::default());
    let generator = UrlGenerator::new(Ok(URL));

    ProfilerLinkLogListener::new(Some(logger.clone()), Some(generator.clone()))
        .on_kernel_response(&create_event(Some("04bb3f"), MAIN_REQUEST))
        .unwrap();

    assert_eq!(1, generator.calls());
    let logs = logger.0.lock().unwrap();
    assert_eq!(1, logs.len());
    assert!(logs[0].starts_with("debug "), "{}", logs[0]);
    assert!(
        logs[0].contains("See profiler at {profiler_url}"),
        "{}",
        logs[0]
    );
    assert!(logs[0].contains("profiler_url="), "{}", logs[0]);
    assert!(logs[0].contains(URL), "{}", logs[0]);
}

#[test]
fn testProfilerLinkLogShouldNotLogWhenNoLogger() {
    let generator = UrlGenerator::new(Ok(URL));

    ProfilerLinkLogListener::new(None, Some(generator.clone()))
        .on_kernel_response(&create_event(Some("04bb3f"), MAIN_REQUEST))
        .unwrap();

    assert_eq!(0, generator.calls());
}

/// Runs the listener with a logger that must not be called; the calls of
/// the URL generator.
fn logs_nothing(generator: Option<&Arc<UrlGenerator>>, event: &ResponseEvent) {
    let logger = Arc::new(Logger::default());

    ProfilerLinkLogListener::new(
        Some(logger.clone()),
        generator.map(|generator| Arc::clone(generator) as _),
    )
    .on_kernel_response(event)
    .unwrap();

    assert_eq!(Vec::<String>::new(), *logger.0.lock().unwrap());
}

#[test]
fn testProfilerLinkLogShouldNotLogWhenNoUrlGenerator() {
    logs_nothing(None, &create_event(Some("04bb3f"), MAIN_REQUEST));
}

#[test]
fn testProfilerLinkLogShouldNotLogWhenNotMainRequest() {
    let generator = UrlGenerator::new(Ok(URL));
    logs_nothing(Some(&generator), &create_event(Some("04bb3f"), SUB_REQUEST));
    assert_eq!(0, generator.calls());
}

#[test]
fn testProfilerLinkLogShouldNotLogWhenNoToken() {
    let generator = UrlGenerator::new(Ok(URL));
    logs_nothing(Some(&generator), &create_event(None, MAIN_REQUEST));
    assert_eq!(0, generator.calls());
}

#[test]
fn testProfilerLinkLogShouldNotLogWhenProfilerRouteIsNotLoaded() {
    let generator = UrlGenerator::new(Err(
        "Unable to generate a URL for the named route \"_profiler\" as such route does not exist.",
    ));
    logs_nothing(
        Some(&generator),
        &create_event(Some("04bb3f"), MAIN_REQUEST),
    );
    assert_eq!(1, generator.calls());
}
