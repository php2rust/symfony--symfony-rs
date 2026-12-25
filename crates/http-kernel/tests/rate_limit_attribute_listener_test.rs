//! RateLimitAttributeListenerTest.php and RateLimitTest.php at
//! symfony/http-kernel v8.1.15. Names and assertions are PHPUnit's; the
//! stubs (`LimiterInterface`, `RateLimiterFactoryInterface`,
//! `ServiceProviderInterface`) are Rust implementations that answer as the
//! PHPUnit stubs are configured.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/RateLimitAttributeListenerTest.php Tests/Attribute/RateLimitTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php_date::DateTimeImmutable;
use php_value::object::Closure;
use php_value::{Handle, PhpString, Value, php_array};
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};
use symfony_expression_language::expression::Expression;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::argument_resolver::ArgumentResolver;
use symfony_http_kernel::controller::{
    Controller, ControllerResolverInterface, ControllerResult, as_request,
};
use symfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use symfony_http_kernel::event::{ControllerArgumentsEvent, ExpressionEvaluator};
use symfony_http_kernel::exception::{HttpException, Throwable, instance_of, message_of};
use symfony_http_kernel::http_kernel::{HttpKernel, HttpKernelInterface, KernelEvents, Options};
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

fn create(uri: impl AsRef<[u8]>, method: &str, remote_addr: Option<&str>) -> RequestHandle {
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

#[rstest]
#[case::plain(b"/login", "1.2.3.4~/login")]
#[case::encoded_letter(b"/l%6Fgin", "1.2.3.4~/login")]
#[case::lowercase_hex(b"/l%6fgin", "1.2.3.4~/login")]
#[case::fully_encoded(b"/%6C%6F%67%69%6E", "1.2.3.4~/login")]
#[case::encoded_slash(b"/users/a%2fb", "1.2.3.4~/users/a/b")]
#[case::space_and_control_characters(b"/users/a%20b%0A%00", "1.2.3.4~/users/a%20b%0A%00")]
#[case::invalid_utf_8(b"/users/%ff", "1.2.3.4~/users/%FF")]
#[case::raw_invalid_utf_8(b"/users/\xff", "1.2.3.4~/users/%FF")]
#[case::utf_8(b"/caf%c3%a9", "1.2.3.4~/caf%C3%A9")]
#[case::raw_utf_8(b"/caf\xc3\xa9", "1.2.3.4~/caf%C3%A9")]
#[case::plus_is_not_a_space(b"/users/a+b", "1.2.3.4~/users/a%2Bb")]
#[case::decoded_only_once(b"/l%256Fgin", "1.2.3.4~/l%256Fgin")]
fn testDefaultKeyNormalizesThePercentEncoding(#[case] path: &[u8], #[case] expected_key: &str) {
    let (listener, used_key, _) = make_listener(true);
    listener
        .on_kernel_controller_attribute(&make_event(
            api(),
            create(path, "POST", Some("1.2.3.4")),
            None,
        ))
        .unwrap();

    assert_eq!(Some(expected_key.to_owned()), used(&used_key));
}

#[rstest]
#[case::ipv4("192.0.2.1", "192.0.2.1~/login")]
#[case::ipv6("2001:db8:1:2::1", "2001:db8:1:2::~/login")]
#[case::ipv6_in_the_same_64("2001:db8:1:2:ffff:ffff:ffff:ffff", "2001:db8:1:2::~/login")]
#[case::ipv6_in_another_64("2001:db8:1:3::1", "2001:db8:1:3::~/login")]
#[case::ipv4_mapped_ipv6("::ffff:192.0.2.1", "::ffff:192.0.2.1~/login")]
#[case::not_an_ip("unix:", "unix:~/login")]
fn testDefaultKeyLimitsIpv6ClientsByTheirNetwork(#[case] ip: &str, #[case] expected_key: &str) {
    let (listener, used_key, _) = make_listener(true);
    listener
        .on_kernel_controller_attribute(&make_event(api(), create("/login", "GET", Some(ip)), None))
        .unwrap();

    assert_eq!(Some(expected_key.to_owned()), used(&used_key));
}

/// A resolver that gives every request the same controller.
struct OneController(Controller);

impl ControllerResolverInterface for OneController {
    fn get_controller(&self, _: &RequestHandle) -> Result<Option<Controller>, Throwable> {
        Ok(Some(self.0.clone()))
    }
}

/// The listener is added to `kernel.controller_arguments`, as
/// `getSubscribedEvents()` says when no `ControllerAttributesListener` is
/// loaded: other tests of this process load one.
#[test]
fn testKernelWithoutControllerAttributesListenerConsumesTokens() {
    let dispatcher = Arc::new(EventDispatcher::new());
    let listener = make_listener(false).0;
    dispatcher
        .add_listener(
            KernelEvents::CONTROLLER_ARGUMENTS,
            Listener::closure(move |event, _, _| {
                let event = event.downcast_ref::<ControllerArgumentsEvent>().unwrap();
                listener
                    .on_kernel_controller_arguments(event)
                    .map_err(|e| Box::new(e) as _)
            }),
            -10000,
        )
        .unwrap();
    let controller =
        Controller::new(|_| Ok(ControllerResult::Response(Handle::new(Response::default()))))
            .with_attributes(vec![
                with_key(Expression::object("request.getPathInfo()")).object(),
            ]);
    let kernel = HttpKernel::new(
        dispatcher,
        Arc::new(OneController(controller)),
        Options {
            request_stack: None,
            argument_resolver: Arc::new(ArgumentResolver::default()),
            handle_all_throwables: false,
        },
    );

    let e = kernel
        .handle(
            &create("/", "GET", None),
            <dyn HttpKernelInterface>::MAIN_REQUEST,
            false,
        )
        .unwrap_err();

    assert!(instance_of(
        e.as_ref(),
        "Symfony\\Component\\HttpKernel\\Exception\\TooManyRequestsHttpException"
    ));
}

#[test]
fn testCommaSeparatedMethods() {
    let rl = RateLimit::new("api", None, 1, &["get, POST"]).unwrap();
    assert_eq!(vec!["GET", "POST", "HEAD"], rl.methods);
}
