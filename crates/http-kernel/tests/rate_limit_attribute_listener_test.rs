//! RateLimitAttributeListenerTest.php and RateLimitTest.php at
//! symfony/http-kernel v8.1.11. Names and assertions are PHPUnit's; the
//! stubs (`LimiterInterface`, `RateLimiterFactoryInterface`,
//! `ServiceProviderInterface`) are Rust implementations that answer as the
//! PHPUnit stubs are configured.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/RateLimitAttributeListenerTest.php Tests/Attribute/RateLimitTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php_date::DateTimeImmutable;
use php_value::object::Closure;
use php_value::{Handle, PhpString, Value, php_array};
use symfony_expression_language::expression::Expression;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::{Controller, ControllerResult, as_request};
use symfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use symfony_http_kernel::event::{ControllerArgumentsEvent, ExpressionEvaluator};
use symfony_http_kernel::exception::{HttpException, Throwable, instance_of, message_of};
use symfony_http_kernel::rate_limit_attribute_listener::{
    RateLimit, RateLimitAttributeListener, RateLimiterProvider,
};
use symfony_rate_limiter::exception::Error;
use symfony_rate_limiter::limiter_interface::LimiterInterface;
use symfony_rate_limiter::rate_limit::RateLimit as RateLimitResult;
use symfony_rate_limiter::rate_limiter_factory_interface::RateLimiterFactoryInterface;
use symfony_rate_limiter::reservation::Reservation;

use crate::event_fixtures::kernel;

/// `$this->createStub(LimiterInterface::class)` whose `consume()` returns
/// the result.
struct StubLimiter(RateLimitResult);

impl LimiterInterface for StubLimiter {
    fn reserve(&self, _: i64, _: Option<f64>) -> Result<Reservation, Error> {
        Err(Error::Logic("not stubbed".to_owned()))
    }

    fn consume(&self, _: i64) -> Result<RateLimitResult, Error> {
        Ok(self.0.clone())
    }

    fn reset(&self) -> Result<(), Error> {
        Ok(())
    }
}

/// The factory stub: `create()` returns the limiter and records the key.
struct StubFactory {
    limiter: Arc<StubLimiter>,
    used_key: Arc<Mutex<Option<String>>>,
    creates: Arc<Mutex<usize>>,
}

impl RateLimiterFactoryInterface for StubFactory {
    fn create(&self, key: Option<&str>) -> Result<Arc<dyn LimiterInterface>, Error> {
        *self.used_key.lock().unwrap_or_else(PoisonError::into_inner) = key.map(str::to_owned);
        *self.creates.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        Ok(self.limiter.clone())
    }
}

/// The `ServiceProviderInterface` stub: `has()` is true, `get()` the
/// factory, `getProvidedServices()` `['api' => ...]`.
struct StubLocator(Arc<StubFactory>);

impl RateLimiterProvider for StubLocator {
    fn has(&self, _: &str) -> bool {
        true
    }

    fn get(&self, _: &str) -> Result<Arc<dyn RateLimiterFactoryInterface>, Throwable> {
        Ok(self.0.clone())
    }

    fn provided_services(&self) -> Vec<String> {
        vec!["api".to_owned()]
    }
}

/// The listener, the captured key and the `create()` calls.
type MadeListener = (
    RateLimitAttributeListener,
    Arc<Mutex<Option<String>>>,
    Arc<Mutex<usize>>,
);

/// `makeListener($accept)` / `makeListenerCapturingKey($usedKey)`.
fn make_listener(accept: bool) -> MadeListener {
    let result = RateLimitResult::new(
        if accept { 4 } else { 0 },
        DateTimeImmutable::new("+1 minute", None).unwrap(),
        accept,
        5,
    );
    let used_key = Arc::default();
    let creates = Arc::default();
    let factory = Arc::new(StubFactory {
        limiter: Arc::new(StubLimiter(result)),
        used_key: Arc::clone(&used_key),
        creates: Arc::clone(&creates),
    });
    (
        RateLimitAttributeListener::new(Arc::new(StubLocator(factory))),
        used_key,
        creates,
    )
}

fn used(key: &Arc<Mutex<Option<String>>>) -> Option<String> {
    key.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn make_event(
    attribute: RateLimit,
    request: RequestHandle,
    el: Option<Arc<dyn ExpressionEvaluator>>,
) -> ControllerAttributeEvent {
    let event = ControllerAttributeEvent::new(
        attribute.object(),
        AttributeKernelEvent::ControllerArguments(ControllerArgumentsEvent::with_controller(
            kernel(),
            Controller::new(|_| Ok(ControllerResult::Value(Value::Null))),
            Vec::new(),
            request,
            None,
        )),
    );
    match el {
        Some(el) => event.with_expression_language(el),
        None => event,
    }
}

fn create(uri: &str, method: &str, remote_addr: Option<&str>) -> RequestHandle {
    Handle::new(
        Request::create_with(
            uri,
            Create {
                method: Some(PhpString::from(method)),
                server: remote_addr.map_or_else(php_value::PhpArray::new, |addr| {
                    php_array! { "REMOTE_ADDR" => addr }
                }),
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

fn api() -> RateLimit {
    RateLimit::new("api", None, 1, &[]).unwrap()
}

fn with_key(key: Value) -> RateLimit {
    RateLimit::new("api", Some(key), 1, &[]).unwrap()
}

#[test]
fn testAccepted() {
    let (listener, _, _) = make_listener(true);
    listener
        .on_kernel_controller_attribute(&make_event(api(), create("/", "GET", None), None))
        .unwrap();
}

#[test]
fn testRejectedThrowsWith429AndRetryAfter() {
    let (listener, _, _) = make_listener(false);
    let e = listener
        .on_kernel_controller_attribute(&make_event(api(), create("/", "GET", None), None))
        .unwrap_err();
    let e = e.downcast_ref::<HttpException>().unwrap();
    assert!(e.get_headers().get(&"Retry-After".into()).is_some());
}

#[test]
fn testDefaultKeyDoesNotDependOnTheMethod() {
    let (listener, used_key, _) = make_listener(true);

    let mut keys = Vec::new();
    for method in ["GET", "HEAD", "POST", "FOO"] {
        listener
            .on_kernel_controller_attribute(&make_event(
                api(),
                create("/login", method, Some("1.2.3.4")),
                None,
            ))
            .unwrap();
        keys.push(used(&used_key));
    }

    keys.dedup();
    assert_eq!(vec![Some("1.2.3.4~/login".to_owned())], keys);
}

#[test]
fn testExpressionKey() {
    let (listener, used_key, _) = make_listener(true);
    let request = create("/", "GET", None);
    request.with_mut(|r| r.server_mut().set("REMOTE_ADDR", Value::string("1.2.3.4")));

    listener
        .on_kernel_controller_attribute(&make_event(
            with_key(Expression::object("request.getClientIp()")),
            request,
            Some(Arc::new(ExpressionLanguage::default())),
        ))
        .unwrap();

    assert_eq!(Some("1.2.3.4".to_owned()), used(&used_key));
}

#[test]
fn testClosureKey() {
    let (listener, used_key, _) = make_listener(true);
    listener
        .on_kernel_controller_attribute(&make_event(
            with_key(Closure::object(|arguments| {
                arguments
                    .get(1)
                    .and_then(as_request)
                    .and_then(|r| r.with_mut(Request::get_client_ip).ok().flatten())
                    .map_or(Value::Null, Value::String)
            })),
            create("/", "GET", Some("5.6.7.8")),
            None,
        ))
        .unwrap();

    assert_eq!(Some("5.6.7.8".to_owned()), used(&used_key));
}

#[test]
fn testNonStringKeyThrows() {
    let (listener, _, _) = make_listener(true);
    let e = listener
        .on_kernel_controller_attribute(&make_event(
            with_key(Closure::object(|_| Value::Int(42))),
            create("/", "GET", None),
            None,
        ))
        .unwrap_err();

    assert_eq!(
        (
            instance_of(e.as_ref(), "TypeError"),
            message_of(e.as_ref())
                .to_string_lossy()
                .contains("must evaluate to a string, \"int\" given"),
        ),
        (true, true)
    );
}

#[test]
fn testMethodFilterSkipsNonMatchingMethod() {
    let (listener, _, creates) = make_listener(true);
    listener
        .on_kernel_controller_attribute(&make_event(
            RateLimit::new("api", None, 1, &["POST"]).unwrap(),
            create("/", "GET", None),
            None,
        ))
        .unwrap();

    assert_eq!(0, *creates.lock().unwrap_or_else(PoisonError::into_inner));
}

#[test]
fn testDefaults() {
    let rl = RateLimit::new("api", None, 1, &[]).unwrap();

    assert_eq!(
        (rl.limiter.as_str(), rl.key.is_none(), rl.tokens, rl.methods),
        ("api", true, 1, Vec::<String>::new())
    );
}

#[test]
fn testTokensMustBePositive() {
    let e = RateLimit::new("api", None, 0, &[]).unwrap_err();
    assert!(instance_of(e.as_ref(), "InvalidArgumentException"));
}

#[test]
fn testMethodsAreNormalized() {
    let rl = RateLimit::new("api", None, 1, &["get", "post"]).unwrap();
    assert_eq!(vec!["GET", "POST", "HEAD"], rl.methods);
}
