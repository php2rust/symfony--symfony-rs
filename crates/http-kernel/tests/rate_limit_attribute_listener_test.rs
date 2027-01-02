//! Port of RateLimitAttributeListenerTest.php and RateLimitTest.php. The
//! stubs (`LimiterInterface`, `RateLimiterFactoryInterface`,
//! `ServiceProviderInterface`) are Rust implementations that answer as the
//! PHPUnit stubs are configured.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/RateLimitAttributeListenerTest.php Tests/Attribute/RateLimitTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::object::{Closure, StringableObject};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::cache_attribute::{self, Cache};
use php2rs_rustfony_http_kernel::cache_attribute_listener::CacheAttributeListener;
use php2rs_rustfony_http_kernel::controller::{Controller, Parameter, ResponseHandle, as_request};
use php2rs_rustfony_http_kernel::controller_attribute_event::ControllerAttributeEvent;
use php2rs_rustfony_http_kernel::controller_attributes_listener::ControllerAttributesListener;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::controller_resolver::ClosureObject;
use php2rs_rustfony_http_kernel::error_listener::ErrorListener;
use php2rs_rustfony_http_kernel::event::{ExpressionEvaluator, ResponseEvent};
use php2rs_rustfony_http_kernel::exception::{
    HttpException, PhpClass, PhpException, Throwable, instance_of, message_of,
};
use php2rs_rustfony_http_kernel::http_cache::http_cache::{HttpCache, Options as CacheOptions};
use php2rs_rustfony_http_kernel::http_cache::store::Store;
use php2rs_rustfony_http_kernel::http_kernel::{
    HttpKernel, HttpKernelInterface as _, KernelEvents,
};
use php2rs_rustfony_http_kernel::rate_limit_attribute_listener::{
    RATE_LIMIT_ATTRIBUTE, RateLimit, RateLimitAttributeListener, RateLimiterProvider, RateLimiters,
};
use php2rs_rustfony_http_kernel::throwable_object::throwable_of;
use rstest::rstest;
use symfony_event_dispatcher::{
    Callable, EventDispatcher, EventDispatcherInterface as _, Listener,
};
use symfony_expression_language::expression::Expression;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_rate_limiter::RateLimitExceededEvent;
use symfony_rate_limiter::exception::Error;
use symfony_rate_limiter::limiter_interface::LimiterInterface;
use symfony_rate_limiter::policy::no_limiter::NoLimiter;
use symfony_rate_limiter::rate_limit::RateLimit as RateLimitResult;
use symfony_rate_limiter::rate_limiter_factory::RateLimiterFactory;
use symfony_rate_limiter::rate_limiter_factory_interface::RateLimiterFactoryInterface;
use symfony_rate_limiter::reservation::Reservation;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;

use crate::attribute_kernel::{
    SUB_REQUEST, arguments_event, controller_event, create, handle, handle_main, make_http_kernel,
    null_controller, request_to, responding, response, set_attribute, set_controller,
    subscribe_unloaded,
};
use crate::event_fixtures::{MAIN_REQUEST, kernel};
use crate::http_cache::{CacheDir, content, header, status_response};

const EXPOSING: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\RateLimitExposingHeaders";
const RATE_LIMITED_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\RateLimitedController::__invoke";
const TOO_MANY_REQUESTS: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\TooManyRequestsHttpException";
const RATE_LIMIT_EXCEEDED: &str =
    "Symfony\\Component\\RateLimiter\\Exception\\RateLimitExceededException";
const LIMIT: &str = "X-RateLimit-Limit";
const REMAINING: &str = "X-RateLimit-Remaining";
const RESET: &str = "X-RateLimit-Reset";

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

/// The keys that `create()` was given.
type Keys = Arc<Mutex<Vec<String>>>;

/// The factory stub: `create()` returns the limiter and records the key.
struct StubFactory {
    limiter: Arc<dyn LimiterInterface>,
    keys: Keys,
}

impl RateLimiterFactoryInterface for StubFactory {
    fn create(&self, key: Option<&str>) -> Result<Arc<dyn LimiterInterface>, Error> {
        self.keys
            .lock()
            .unwrap()
            .push(key.unwrap_or_default().to_owned());
        Ok(self.limiter.clone())
    }
}

/// A `ServiceProviderInterface` stub without services.
struct NoLimiters;

impl RateLimiterProvider for NoLimiters {
    fn has(&self, _: &str) -> bool {
        false
    }

    fn get(&self, _: &str) -> Result<Arc<dyn RateLimiterFactoryInterface>, Throwable> {
        Err(PhpException::new(PhpClass::LogicException, "no limiter").throwable())
    }

    fn provided_services(&self) -> Vec<String> {
        Vec::new()
    }
}

fn date(text: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(text, None).unwrap()
}

/// `new RateLimitResult($available, now, $accepted, $limit, +1 minute)`.
fn result(available: i64, accepted: bool, limit: i64) -> RateLimitResult {
    let retry_after = if accepted { "now" } else { "+1 minute" };
    RateLimitResult::new(available, date(retry_after), accepted, limit)
        .with_reset_at(Some(date("+1 minute")))
}

/// `new RateLimitResult(0, new \DateTimeImmutable('+1 minute'), false, 5)`.
fn rejected_without_reset() -> RateLimitResult {
    RateLimitResult::new(0, date("+1 minute"), false, 5)
}

fn listener_of(
    limiters: Vec<(&str, Arc<dyn RateLimiterFactoryInterface>)>,
) -> RateLimitAttributeListener {
    let limiters = limiters
        .into_iter()
        .map(|(name, factory)| (name.to_owned(), factory))
        .collect();
    RateLimitAttributeListener::new(Arc::new(RateLimiters(limiters)), None)
}

fn stub_listener(
    name: &str,
    limiter: Arc<dyn LimiterInterface>,
) -> (RateLimitAttributeListener, Keys) {
    let keys = Keys::default();
    let factory = StubFactory {
        limiter,
        keys: keys.clone(),
    };
    (listener_of(vec![(name, Arc::new(factory))]), keys)
}

/// `makeListenerWithResult($limiterName, $result)`.
fn make_listener_with_result(name: &str, result: RateLimitResult) -> RateLimitAttributeListener {
    stub_listener(name, Arc::new(StubLimiter(result))).0
}

/// `makeListener($accept)`.
fn make_listener(accept: bool) -> RateLimitAttributeListener {
    make_listener_with_result("api", result(if accept { 4 } else { 0 }, accept, 5))
}

/// `makeListenerCapturingKey($usedKey)`.
fn make_listener_capturing_key() -> (RateLimitAttributeListener, Keys) {
    stub_listener("api", Arc::new(StubLimiter(result(4, true, 5))))
}

/// `$usedKey`, and `$usedKey = null` after it.
fn used(keys: &Keys) -> Option<String> {
    std::mem::take(&mut *keys.lock().unwrap()).pop()
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the events take an optional language"
)]
fn language() -> Option<Arc<dyn ExpressionEvaluator>> {
    Some(Arc::new(ExpressionLanguage::new()))
}

fn make_event(attribute: RateLimit, request: &RequestHandle) -> ControllerAttributeEvent {
    arguments_event(
        attribute.object(),
        null_controller(),
        Vec::new(),
        request,
        language(),
    )
}

fn make_controller_event(attribute: Value, request: &RequestHandle) -> ControllerAttributeEvent {
    controller_event(attribute, null_controller(), request, language())
}

fn api() -> RateLimit {
    limited("api")
}

fn limited(limiter: &str) -> RateLimit {
    RateLimit::new(limiter, None, 1, &[]).unwrap()
}

fn with_key(limiter: &str, key: Value) -> RateLimit {
    RateLimit::new(limiter, Some(key), 1, &[]).unwrap()
}

fn get(uri: &str) -> RequestHandle {
    create(uri, "GET", None)
}

/// `$listener->onKernelResponse()` for the request and the response.
fn on_response(request: &RequestHandle, response: &ResponseHandle) {
    RateLimitAttributeListener::on_kernel_response(&ResponseEvent::new(
        kernel(),
        request.clone(),
        MAIN_REQUEST,
        response.clone(),
        None,
    ))
    .unwrap();
}

/// The three `X-RateLimit-*` headers' limit and remaining values.
fn quota(response: &ResponseHandle) -> (Option<String>, Option<String>) {
    (header(response, LIMIT), header(response, REMAINING))
}

fn expected(limit: &str, remaining: &str) -> (Option<String>, Option<String>) {
    (Some(limit.to_owned()), Some(remaining.to_owned()))
}

fn number(response: &ResponseHandle, name: &str) -> i64 {
    header(response, name).unwrap().parse().unwrap()
}

fn assert_no_headers(response: &ResponseHandle) {
    for name in [LIMIT, REMAINING, RESET] {
        assert_eq!(None, header(response, name), "{name}");
    }
}

fn directive(response: &ResponseHandle, name: &str) -> bool {
    response.with(|r| r.headers().has_cache_control_directive(name))
}

/// `$response->setPublic(); $response->setMaxAge(3600);`
fn publicly_cacheable() -> ResponseHandle {
    let response = response("ok");
    response.with_mut(|r| {
        r.set_public().unwrap();
        r.set_max_age(3600).unwrap();
    });
    response
}

fn now() -> i64 {
    date("now").get_timestamp()
}

fn accept(listener: &RateLimitAttributeListener, attribute: RateLimit, request: &RequestHandle) {
    listener
        .on_kernel_controller_attribute(&make_event(attribute, request), None)
        .unwrap();
}

/// The `TooManyRequestsHttpException`.
fn reject(
    listener: &RateLimitAttributeListener,
    attribute: RateLimit,
    request: &RequestHandle,
) -> Throwable {
    let e = listener
        .on_kernel_controller_attribute(&make_event(attribute, request), None)
        .unwrap_err();
    assert!(instance_of(&*e, TOO_MANY_REQUESTS));
    e
}

fn has_retry_after(e: &Throwable) -> bool {
    let e = e.downcast_ref::<HttpException>().unwrap();
    e.get_headers().get(&"Retry-After".into()).is_some()
}

#[test]
fn testAccepted() {
    accept(&make_listener(true), api(), &get("/"));
}

#[test]
fn testAcceptedSetsRateLimitHeadersOnResponse() {
    let request = get("/");
    accept(&make_listener(true), api().expose_headers(true), &request);

    let response = response("");
    on_response(&request, &response);

    assert_eq!(expected("5", "4"), quota(&response));
    let reset = number(&response, RESET) - now();
    assert!((51..=61).contains(&reset), "{reset}");
}

#[test]
fn testAddingHeadersMarksResponsePrivate() {
    let request = get("/");
    accept(&make_listener(true), api().expose_headers(true), &request);

    let response = publicly_cacheable();
    on_response(&request, &response);

    assert!(directive(&response, "private"));
    assert!(!directive(&response, "public"));
}

#[test]
fn testAddingHeadersMarksTargetedCacheControlFieldsPrivate() {
    let request = get("/");
    accept(&make_listener(true), api().expose_headers(true), &request);

    let response = response("");
    response.with_mut(|r| {
        r.set_public().unwrap();
        r.headers_mut()
            .set(b"CDN-Cache-Control", "public, max-age=3600", true)
            .unwrap();
    });
    on_response(&request, &response);

    assert_eq!(
        (Some("private".to_owned()), Some("private".to_owned())),
        (
            header(&response, "Cache-Control"),
            header(&response, "CDN-Cache-Control")
        )
    );
}

#[test]
fn testResponseWithoutHeadersKeepsItsCacheControl() {
    let response = publicly_cacheable();
    on_response(&get("/"), &response);

    assert!(directive(&response, "public"));
}

/// `new RateLimiterFactory($config, new InMemoryStorage())`.
fn factory(name: &str, config: &PhpArray) -> Arc<dyn RateLimiterFactoryInterface> {
    let mut config = config.clone();
    config.insert("id", Value::string(name));
    Arc::new(RateLimiterFactory::new(&config, Arc::new(InMemoryStorage::new())).unwrap())
}

fn fixed_window(limit: i64) -> PhpArray {
    php_array! { "policy" => "fixed_window", "limit" => limit, "interval" => "1 minute" }
}

fn sliding_window(limit: i64) -> PhpArray {
    php_array! { "policy" => "sliding_window", "limit" => limit, "interval" => "1 minute" }
}

fn token_bucket(limit: i64) -> PhpArray {
    php_array! {
        "policy" => "token_bucket",
        "limit" => limit,
        "rate" => php_array! { "interval" => "1 minute", "amount" => 1 },
    }
}

#[test]
fn testRealFixedWindowLimiterHeaderSequenceAcrossCalls() {
    let listener = listener_of(vec![("api", factory("api", &fixed_window(5)))]);
    let mut reset_at = None;

    for remaining in ["4", "3", "2", "1", "0"] {
        let request = create("/", "GET", Some("1.2.3.4"));
        accept(&listener, api().expose_headers(true), &request);

        let response = response("");
        on_response(&request, &response);

        // the reset is the window's end, then stays constant for every call within the window
        let reset = number(&response, RESET);
        let reset_at = *reset_at.get_or_insert(reset);
        assert!((now() + 60 - reset_at).abs() <= 1);

        assert_eq!(expected("5", remaining), quota(&response));
        assert_eq!(reset_at, reset);
    }

    let request = create("/", "GET", Some("1.2.3.4"));
    reject(&listener, api().expose_headers(true), &request);

    let response = status_response("", 429);
    on_response(&request, &response);

    assert_eq!(Some("0"), header(&response, REMAINING).as_deref());
    assert_eq!(reset_at, Some(number(&response, RESET)));
}

#[test]
fn testNoLimitStackedWithBoundedLimiterOnlyBoundedOneIsReported() {
    let request = get("/");

    let bounded = make_listener_with_result("bounded", result(2, true, 5));
    accept(&bounded, limited("bounded").expose_headers(true), &request);

    let (unbounded, _) = stub_listener("unbounded", Arc::new(NoLimiter));
    accept(
        &unbounded,
        limited("unbounded").expose_headers(true),
        &request,
    );

    let response = response("");
    on_response(&request, &response);

    assert_eq!(expected("5", "2"), quota(&response));
}

#[test]
fn testRejectedLimiterOverridesAcceptedEvenWithHigherRemainingCalls() {
    let request = get("/");
    let accepted = make_listener_with_result("api", result(1, true, 5));
    accept(&accepted, api().expose_headers(true), &request);

    // rejected despite a higher remaining count: it didn't have enough tokens for this call
    let rejected = make_listener_with_result(
        "other",
        RateLimitResult::new(3, date("+2 minutes"), false, 5)
            .with_reset_at(Some(date("+2 minutes"))),
    );
    reject(&rejected, limited("other").expose_headers(true), &request);

    let response = status_response("", 429);
    on_response(&request, &response);

    assert_eq!(expected("5", "3"), quota(&response));
}

#[test]
fn testHeadersFalseSuppressesHeaders() {
    let request = get("/");
    accept(&make_listener(true), api().expose_headers(false), &request);

    let response = response("");
    on_response(&request, &response);

    assert_no_headers(&response);
}

#[test]
fn testHeadersFalseExcludesLimiterEvenWhenMoreRestrictive() {
    let request = get("/");

    // tighter, but opted out of exposing its state
    let sensitive = make_listener_with_result("login", result(1, true, 5));
    accept(&sensitive, limited("login").expose_headers(false), &request);

    let generic = make_listener_with_result("api", result(90, true, 100));
    accept(&generic, api().expose_headers(true), &request);

    let response = response("");
    on_response(&request, &response);

    assert_eq!(expected("100", "90"), quota(&response));
}

#[test]
fn testHeadersFalseOnRejectingLimiterStillThrowsWithRetryAfterButNoRateLimitHeaders() {
    let request = get("/");
    let sensitive = make_listener_with_result("login", rejected_without_reset());

    let e = reject(&sensitive, limited("login").expose_headers(false), &request);
    assert!(has_retry_after(&e));

    let response = status_response("", 429);
    on_response(&request, &response);

    assert_no_headers(&response);
}

#[test]
fn testAppPresetHeaderKeepsTheWholeTripletUntouched() {
    let request = get("/");
    accept(&make_listener(true), api().expose_headers(true), &request);

    let response = publicly_cacheable();
    response.with_mut(|r| {
        r.headers_mut()
            .set(LIMIT.as_bytes(), "custom", true)
            .unwrap();
    });
    on_response(&request, &response);

    assert_eq!((Some("custom".to_owned()), None), quota(&response));
    assert_eq!(None, header(&response, RESET));
    assert!(directive(&response, "public"));
}

#[test]
fn testUnrelatedRequestAttributeIsIgnored() {
    let request = get("/");
    set_attribute(
        &request,
        RATE_LIMIT_ATTRIBUTE,
        Value::string("a route default"),
    );
    accept(&make_listener(true), api().expose_headers(true), &request);

    let response = response("");
    on_response(&request, &response);

    // the route default is replaced, not dereferenced
    assert_eq!(expected("5", "4"), quota(&response));
}

#[test]
fn testRejectingLimiterWithoutResetTimeSuppressesAnotherLimitersHeaders() {
    let request = get("/");
    let accepted = make_listener_with_result("api", result(90, true, 100));
    accept(&accepted, api().expose_headers(true), &request);

    // a limiter with no reset time never becomes the candidate, so it must clear the accepted one
    let rejected = make_listener_with_result("other", rejected_without_reset());
    reject(&rejected, limited("other").expose_headers(true), &request);

    let response = status_response("", 429);
    on_response(&request, &response);

    assert_no_headers(&response);
}

fn attributes_listener(events: &[(&str, &[&str])]) -> ControllerAttributesListener {
    ControllerAttributesListener::new(
        events
            .iter()
            .map(|(event, classes)| {
                let classes = classes.iter().map(|class| (*class).to_owned()).collect();
                ((*event).to_owned(), classes)
            })
            .collect(),
    )
}

/// `makeRealKernelWithLimiters($configByName, $withErrorHandling)`.
fn make_real_kernel(configs: &[(&str, PhpArray)], with_error_handling: bool) -> Arc<HttpKernel> {
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_subscriber(Arc::new(attributes_listener(&[(
            KernelEvents::CONTROLLER_ARGUMENTS,
            &[RateLimit::CLASS],
        )])))
        .unwrap();
    let limiters = configs
        .iter()
        .map(|(name, config)| (*name, factory(name, config)))
        .collect();
    dispatcher
        .add_subscriber(Arc::new(listener_of(limiters)))
        .unwrap();

    if with_error_handling {
        // a non-error response makes handleThrowable() stamp the 429 and Retry-After itself
        let controller = Value::new_object(ClosureObject::anonymous(
            responding(|_| Ok(response("error"))),
            Vec::<String>::new(),
        ));
        dispatcher
            .add_subscriber(Arc::new(ErrorListener::new(
                controller,
                None,
                false,
                Vec::new(),
                Vec::new(),
            )))
            .unwrap();
    }
    make_http_kernel(dispatcher, None, Vec::new())
}

/// A controller with these attributes that answers `ok`.
fn ok_controller(attributes: impl IntoIterator<Item = RateLimit>) -> Controller {
    responding(|_| Ok(response("ok")))
        .with_attributes(attributes.into_iter().map(RateLimit::object))
}

/// `new RateLimitedController()`.
fn rate_limited() -> Controller {
    ok_controller([api().expose_headers(true)])
}

/// `handleThrough($kernel, $controller)`.
fn handle_through(kernel: &HttpKernel, controller: Controller) -> ResponseHandle {
    handle_main(kernel, &request_to("/", controller))
}

fn status(response: &ResponseHandle) -> i64 {
    response.with(Response::get_status_code)
}

#[rstest]
#[case::fixed_window(fixed_window)]
#[case::sliding_window(sliding_window)]
#[case::token_bucket(token_bucket)]
fn testHeadersReachTheResponseThroughARealKernelDispatch(#[case] config: fn(i64) -> PhpArray) {
    let kernel = make_real_kernel(&[("api", config(5))], false);

    for remaining in ["4", "3"] {
        let response = handle_through(&kernel, rate_limited());

        assert_eq!(200, status(&response));
        assert_eq!(expected("5", remaining), quota(&response));
        let reset = number(&response, RESET) - now();
        assert!((1..=121).contains(&reset), "{reset}");
    }
}

#[test]
fn testAttributeExtendingRateLimitIsAppliedThroughARealKernel() {
    let kernel = make_real_kernel(&[("api", fixed_window(5))], false);
    let extended = RateLimit::new_of_class(EXPOSING, "api", None, 1, &[]).unwrap();

    let response = handle_through(&kernel, ok_controller([extended.expose_headers(true)]));

    assert_eq!(expected("5", "4"), quota(&response));
}

#[rstest]
#[case::fixed_window(fixed_window)]
#[case::sliding_window(sliding_window)]
#[case::token_bucket(token_bucket)]
fn testSharedCacheDoesNotServeOneClientsQuotaToAnother(#[case] config: fn(i64) -> PhpArray) {
    let kernel = make_real_kernel(&[("api", config(100))], false);
    let dir = CacheDir::new();
    let cache = HttpCache::new(
        kernel,
        Arc::new(Store::new(dir.path(), None).unwrap()),
        None,
        CacheOptions::default(),
    );

    let get_from = |ip: &str| {
        let request = create("/", "GET", Some(ip));
        let attribute = with_key("api", Value::string("shared")).expose_headers(true);
        set_controller(
            &request,
            responding(|_| Ok(publicly_cacheable())).with_attributes([attribute.object()]),
        );
        cache.handle(&request, MAIN_REQUEST, true).unwrap()
    };

    // a literal key puts both clients on one counter, so a leak shows as a stale number
    let a = get_from("1.1.1.1");
    let b = get_from("2.2.2.2");

    assert_eq!(Some("99"), header(&a, REMAINING).as_deref());
    assert_eq!(
        Some("98"),
        header(&b, REMAINING).as_deref(),
        "client B must consume its own call, not be served A's cached counters"
    );
    assert!(directive(&a, "private"));
    assert!(!directive(&a, "public"));
}

/// `#[Cache(smaxage: 3600)]`.
fn shared_cache() -> Cache {
    Cache {
        smaxage: Some(3600.into()),
        ..Cache::default()
    }
}

/// `#[Cache(maxage: 3600, target: 'CDN')]`.
fn cdn_cache() -> Cache {
    let cache = Cache {
        maxage: Some(3600.into()),
        ..Cache::default()
    };
    cache.with_target(&["CDN"]).unwrap()
}

#[rstest]
#[case::cache_control(shared_cache(), None)]
#[case::cdn_cache_control(cdn_cache(), Some("private"))]
fn testCacheAttributeCannotReShareThePerClientHeaders(
    #[case] cache: Cache,
    #[case] expected_cdn_cache_control: Option<&str>,
) {
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_subscriber(Arc::new(attributes_listener(&[
            (
                KernelEvents::CONTROLLER_ARGUMENTS,
                &[RateLimit::CLASS, cache_attribute::CLASS],
            ),
            (KernelEvents::RESPONSE, &[cache_attribute::CLASS]),
        ])))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(CacheAttributeListener::new()))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(listener_of(vec![(
            "api",
            factory("api", &fixed_window(5)),
        )])))
        .unwrap();

    let kernel = make_http_kernel(dispatcher, None, Vec::new());
    let controller = responding(|_| Ok(response("ok")))
        .with_attributes([cache.value(), api().expose_headers(true).object()]);
    let response = handle_through(&kernel, controller);

    // #[Cache] processes the response at priority 10000, so the listener runs after it and privacy wins
    assert_eq!(Some("4"), header(&response, REMAINING).as_deref());
    assert!(directive(&response, "private"));
    assert!(!directive(&response, "public"));
    assert_eq!(
        expected_cdn_cache_control,
        header(&response, "CDN-Cache-Control").as_deref()
    );
}

#[rstest]
#[case::fixed_window(fixed_window)]
#[case::sliding_window(sliding_window)]
#[case::token_bucket(token_bucket)]
fn testRejectionThroughARealKernelKeepsTheHeadersOnThe429(#[case] config: fn(i64) -> PhpArray) {
    // limit 1 so the second call is always the rejection, whatever the policy
    let kernel = make_real_kernel(&[("api", config(1))], true);

    let accepted = handle_through(&kernel, rate_limited());
    let rejected = handle_through(&kernel, rate_limited());

    assert_eq!((200, 429), (status(&accepted), status(&rejected)));

    // Retry-After is a plain delta in seconds, never an epoch
    let retry_after = number(&rejected, "Retry-After");
    assert!((1..=3600).contains(&retry_after), "{retry_after}");

    assert_eq!(expected("1", "0"), quota(&rejected));
    assert!(number(&rejected, RESET) > now());
    assert!(directive(&rejected, "private"));
}

/// `new StackedRateLimitController()`, or its variant whose tight limiter
/// opted out.
fn stacked(tight_exposed: bool) -> Controller {
    let key = || Value::string("k");
    ok_controller([
        with_key("generous", key()).expose_headers(true),
        with_key("tight", key()).expose_headers(tight_exposed),
    ])
}

#[test]
fn testStackedLimitersThroughARealKernelReportTheTightestOne() {
    let kernel = make_real_kernel(
        &[("generous", fixed_window(100)), ("tight", fixed_window(5))],
        false,
    );

    let first = handle_through(&kernel, stacked(true));
    // the tight limiter is reported, not the generous one
    assert_eq!(expected("5", "4"), quota(&first));

    let second = handle_through(&kernel, stacked(true));
    assert_eq!(Some("3"), header(&second, REMAINING).as_deref());
}

#[test]
fn testStackedLimitersThroughARealKernelNormalizeByTokenCost() {
    let kernel = make_real_kernel(
        &[
            ("cheap", fixed_window(1000)),
            // 10 calls left at 10 tokens each, so this is the tighter one despite the bigger limit
            ("pricey", fixed_window(100)),
        ],
        false,
    );
    let key = || Value::string("k");
    let pricey = RateLimit::new("pricey", Some(key()), 10, &[]).unwrap();

    let response = handle_through(
        &kernel,
        ok_controller([
            with_key("cheap", key()).expose_headers(true),
            pricey.expose_headers(true),
        ]),
    );

    assert_eq!(expected("10", "9"), quota(&response));
}

/// The 429 of the second request to the stacked limiters.
fn stacked_rejection(tight_exposed: bool) -> ResponseHandle {
    let kernel = make_real_kernel(
        &[("generous", fixed_window(100)), ("tight", fixed_window(1))],
        true,
    );
    handle_through(&kernel, stacked(tight_exposed));
    let rejected = handle_through(&kernel, stacked(tight_exposed));
    assert_eq!(429, status(&rejected));
    rejected
}

#[test]
fn testStackedRejectingLimiterSpeaksForThe429ThroughARealKernel() {
    let rejected = stacked_rejection(true);

    // the rejecting limiter, not the generous one
    assert_eq!(expected("1", "0"), quota(&rejected));

    // the reset and Retry-After describe the same limiter, so they must not contradict
    let reset_in = number(&rejected, RESET) - now();
    assert!(reset_in >= number(&rejected, "Retry-After") - 1);
}

#[test]
fn testStackedRejectingOptedOutLimiterLeaksNothingThroughARealKernel() {
    let rejected = stacked_rejection(false);

    assert!(header(&rejected, "Retry-After").is_some());
    assert_no_headers(&rejected);
}

#[test]
fn testOptInDefaultHoldsThroughARealKernel() {
    let kernel = make_real_kernel(&[("api", fixed_window(1))], true);
    let bare = || responding(|_| Ok(publicly_cacheable())).with_attributes([api().object()]);

    let accepted = handle_through(&kernel, bare());

    assert_eq!(200, status(&accepted));
    assert_no_headers(&accepted);
    assert!(
        directive(&accepted, "public"),
        "an opted-out limiter must not force the response private"
    );

    let rejected = handle_through(&kernel, bare());
    assert_eq!(429, status(&rejected));
    assert!(header(&rejected, "Retry-After").is_some());
}

/// Rust has no PHP warning to fail on.
#[test]
fn testNoLimitPolicyThroughARealKernelEmitsNothingAndNoWarning() {
    for tokens in [1, 3] {
        let kernel = make_real_kernel(&[("api", php_array! { "policy" => "no_limit" })], false);
        let attribute = RateLimit::new("api", None, tokens, &[]).unwrap();

        let response = handle_through(&kernel, ok_controller([attribute.expose_headers(true)]));

        assert_eq!(200, status(&response));
        assert_no_headers(&response);
    }
}

#[test]
fn testSubRequestResponseIsLeftAloneThroughARealKernel() {
    let kernel = make_real_kernel(&[("api", fixed_window(5))], false);

    // same client as handleThrough(), so both hit the same limiter key
    let sub_response = kernel
        .handle(&request_to("/", rate_limited()), SUB_REQUEST, true)
        .unwrap();

    assert_no_headers(&sub_response);

    // the limiter still ran for the fragment, only the header emission was skipped
    let main_response = handle_through(&kernel, rate_limited());
    assert_eq!(
        Some("3"),
        header(&main_response, REMAINING).as_deref(),
        "the sub-request consumed one, the main request the next"
    );
}

#[test]
fn testRejectedThrowsWith429AndRetryAfter() {
    let e = reject(&make_listener(false), api(), &get("/"));
    assert!(has_retry_after(&e));
}

/// The kernel whose listener rejects, with the attribute at both events.
fn rejecting_kernel(resolvers: Vec<Arc<dyn ValueResolverInterface>>) -> Arc<HttpKernel> {
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_subscriber(Arc::new(attributes_listener(&[
            (KernelEvents::CONTROLLER, &[RateLimit::CLASS]),
            (KernelEvents::CONTROLLER_ARGUMENTS, &[RateLimit::CLASS]),
        ])))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(make_listener(false)))
        .unwrap();
    make_http_kernel(dispatcher, None, resolvers)
}

#[test]
fn testRejectionThroughARealKernelIsHandedToTheControllerParameterTypedToReceiveIt() {
    let controller = responding(|arguments| {
        let exception = throwable_of(&arguments[0]);
        Ok(response(
            match exception.as_ref().and_then(|e| e.downcast_ref::<Error>()) {
                Some(Error::RateLimitExceeded(rate_limit)) => {
                    format!(
                        "limited for {}",
                        rate_limit.get_retry_after().get_timestamp()
                    )
                }
                _ => "ok".to_owned(),
            },
        ))
    })
    .with_parameters([Parameter::new("exception")
        .typed(RATE_LIMIT_EXCEEDED)
        .nullable()
        .with_default(Value::Null)])
    .with_attributes([api().expose_headers(true).object()]);

    let response = handle_through(&rejecting_kernel(Vec::new()), controller);

    let text = content(&response).unwrap();
    assert!(text.starts_with("limited for "), "{text}");
    assert_eq!(Some("0"), header(&response, REMAINING).as_deref());
}

#[test]
fn testDefaultKeyDoesNotDependOnTheMethod() {
    let (listener, keys) = make_listener_capturing_key();

    let mut used_keys = Vec::new();
    for method in ["GET", "HEAD", "POST", "FOO"] {
        accept(&listener, api(), &create("/login", method, Some("1.2.3.4")));
        used_keys.push(used(&keys));
    }

    used_keys.dedup();
    assert_eq!(vec![Some("1.2.3.4~/login".to_owned())], used_keys);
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
    let request = create(path, "POST", Some("1.2.3.4"));
    assert_eq!(Some(expected_key), used_key(api(), &request).as_deref());
}

#[rstest]
#[case::ipv4("192.0.2.1", "192.0.2.1~/login")]
#[case::ipv6("2001:db8:1:2::1", "2001:db8:1:2::~/login")]
#[case::ipv6_in_the_same_64("2001:db8:1:2:ffff:ffff:ffff:ffff", "2001:db8:1:2::~/login")]
#[case::ipv6_in_another_64("2001:db8:1:3::1", "2001:db8:1:3::~/login")]
#[case::ipv4_mapped_ipv6("::ffff:192.0.2.1", "::ffff:192.0.2.1~/login")]
#[case::not_an_ip("unix:", "unix:~/login")]
fn testDefaultKeyLimitsIpv6ClientsByTheirNetwork(#[case] ip: &str, #[case] expected_key: &str) {
    let request = create("/login", "GET", Some(ip));
    assert_eq!(Some(expected_key), used_key(api(), &request).as_deref());
}

/// The key that `create()` is given for the attribute and the request.
fn used_key(attribute: RateLimit, request: &RequestHandle) -> Option<String> {
    let (listener, keys) = make_listener_capturing_key();
    accept(&listener, attribute, request);
    used(&keys)
}

#[test]
fn testExpressionKey() {
    let request = get("/");
    request.with_mut(|r| {
        r.server_mut().set("REMOTE_ADDR", Value::string("1.2.3.4"));
    });

    let key = Expression::object("request.getClientIp()");
    assert_eq!(
        Some("1.2.3.4"),
        used_key(with_key("api", key), &request).as_deref()
    );
}

#[test]
fn testClosureKey() {
    let key = Closure::object(|arguments| {
        as_request(&arguments[1])
            .and_then(|r| r.with_mut(Request::get_client_ip).ok().flatten())
            .map_or(Value::Null, Value::String)
    });
    assert_eq!(
        Some("5.6.7.8"),
        used_key(with_key("api", key), &create("/", "GET", Some("5.6.7.8"))).as_deref()
    );
}

/// The message of the `\TypeError` for the attribute.
fn type_error(attribute: RateLimit) -> String {
    let e = make_listener(true)
        .on_kernel_controller_attribute(&make_event(attribute, &get("/")), None)
        .unwrap_err();
    assert!(instance_of(&*e, "TypeError"));
    message_of(&*e).to_string_lossy().into_owned()
}

fn forty_two() -> Value {
    Closure::object(|_| Value::Int(42))
}

#[test]
fn testNonStringKeyThrows() {
    let message = type_error(with_key("api", forty_two()));
    assert!(message.contains("must evaluate to a string, \"int\" given"));
}

#[test]
fn testNonStringKeyErrorNamesTheExtendingAttribute() {
    assert_eq!(
        "The value of the \"$key\" option of the \"Symfony\\Component\\HttpKernel\\Tests\\EventListener\\RateLimitExposingHeaders\" attribute must evaluate to a string, \"int\" given.",
        type_error(RateLimit::new_of_class(EXPOSING, "api", Some(forty_two()), 1, &[]).unwrap())
    );
}

#[rstest]
#[case::string_attribute("ticket-sale-{conference}", "ticket-sale-symfonycon")]
#[case::integer_attribute("ticket-sale-{year}", "ticket-sale-2026")]
#[case::stringable_attribute("ticket-sale-{city}", "ticket-sale-amsterdam")]
#[case::several_placeholders("{conference}-{year}", "symfonycon-2026")]
#[case::braces_around_no_name(
    "ticket-sale-{}-{ conference }-{conference",
    "ticket-sale-{}-{ conference }-{conference"
)]
fn testKeyPlaceholdersAreReplacedByRequestAttributes(
    #[case] key: &str,
    #[case] expected_key: &str,
) {
    let (listener, keys) = make_listener_capturing_key();
    let request = get("/");
    set_attribute(&request, "conference", Value::string("symfonycon"));
    set_attribute(&request, "year", Value::Int(2026));
    set_attribute(
        &request,
        "city",
        StringableObject::object("Stringable@anonymous", "amsterdam"),
    );

    let attribute = with_key("api", Value::string(key)).object();
    listener
        .on_kernel_controller_attribute(&make_controller_event(attribute, &request), None)
        .unwrap();

    assert_eq!(Some(expected_key), used(&keys).as_deref());
}

#[test]
fn testKeyPlaceholdersAreCastLikeTheControllerArgument() {
    let (listener, keys) = make_listener_capturing_key();
    let request = get("/");
    set_attribute(&request, "id", Value::string("07"));
    let event = controller_event(
        with_key("api", Value::string("user-{id}")).object(),
        null_controller().with_parameters([Parameter::new("id").typed("int")]),
        &request,
        None,
    );

    listener
        .on_kernel_controller_attribute(&event, None)
        .unwrap();

    assert_eq!(Some("user-7"), used(&keys).as_deref());
}

/// The exception for the key `ticket-sale-{conference}` of
/// `RateLimitedController::__invoke()`.
fn unresolved_placeholder(request: &RequestHandle) -> Throwable {
    let event = controller_event(
        with_key("api", Value::string("ticket-sale-{conference}")).object(),
        rate_limited().with_name(RATE_LIMITED_CONTROLLER),
        request,
        None,
    );
    make_listener(true)
        .on_kernel_controller_attribute(&event, None)
        .unwrap_err()
}

#[test]
fn testMissingRequestAttributeThrows() {
    let e = unresolved_placeholder(&get("/"));

    assert!(instance_of(&*e, "LogicException"));
    assert_eq!(
        "Cannot resolve the \"{conference}\" placeholder in the key of the \"#[RateLimit]\" attribute of \"Symfony\\Component\\HttpKernel\\Tests\\EventListener\\RateLimitedController::__invoke()\": the request has no \"conference\" attribute.",
        message_of(&*e).to_string_lossy()
    );
}

#[rstest]
#[case::null(Value::Null, "null")]
#[case::array(Value::Array(php_array! { "slug" => "symfonycon" }), "array")]
fn testInvalidRequestAttributeThrows(#[case] value: Value, #[case] type_name: &str) {
    let request = get("/");
    set_attribute(&request, "conference", value);
    let e = unresolved_placeholder(&request);

    assert!(instance_of(&*e, "TypeError"));
    assert_eq!(
        format!(
            "Cannot resolve the \"{{conference}}\" placeholder in the key of the \"#[RateLimit]\" attribute of \"Symfony\\Component\\HttpKernel\\Tests\\EventListener\\RateLimitedController::__invoke()\": the \"conference\" request attribute must be a string, an integer or a \"Stringable\" object, \"{type_name}\" given."
        ),
        message_of(&*e).to_string_lossy()
    );
}

/// The dispatched events: the rate limit, the limiter's name and the key.
type Exceeded = Arc<Mutex<Vec<(RateLimitResult, Option<String>, Option<String>)>>>;

fn dispatcher_noting_exceeded() -> (EventDispatcher, Exceeded) {
    let exceeded = Exceeded::default();
    let noted = exceeded.clone();
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_listener(
            RateLimitExceededEvent::CLASS,
            Listener::closure(move |event, _, _| {
                let event = event.downcast_ref::<RateLimitExceededEvent>().unwrap();
                noted.lock().unwrap().push((
                    event.get_rate_limit().clone(),
                    event.get_limiter_name().map(str::to_owned),
                    event.get_key().map(str::to_owned),
                ));
                Ok(())
            }),
            0,
        )
        .unwrap();
    (dispatcher, exceeded)
}

#[test]
fn testRejectedDispatchesRateLimitExceededEvent() {
    let result = rejected_without_reset();
    let (dispatcher, exceeded) = dispatcher_noting_exceeded();
    let request = create("/", "GET", Some("9.9.9.9"));

    let e = make_listener_with_result("api", result.clone())
        .on_kernel_controller_attribute(&make_event(api(), &request), Some(&dispatcher))
        .unwrap_err();

    assert!(instance_of(&*e, TOO_MANY_REQUESTS));
    assert_eq!(
        vec![(result, Some("api".to_owned()), Some("9.9.9.9~/".to_owned()))],
        *exceeded.lock().unwrap()
    );
}

#[test]
fn testAcceptedDoesNotDispatchEvent() {
    let (dispatcher, exceeded) = dispatcher_noting_exceeded();

    make_listener(true)
        .on_kernel_controller_attribute(&make_event(api(), &get("/")), Some(&dispatcher))
        .unwrap();

    assert!(exceeded.lock().unwrap().is_empty());
}

#[rstest]
#[case::default_key(None, "1.2.3.4~/")]
#[case::literal_key(Some(Value::string("shared")), "shared")]
#[case::key_with_placeholders(Some(Value::string("user-{id}")), "user-42")]
#[case::expression_not_reading_args(Some(Expression::object("request.getClientIp()")), "1.2.3.4")]
fn testKeyNotReadingArgumentsIsConsumedBeforeTheArgumentsAreResolved(
    #[case] key: Option<Value>,
    #[case] expected_key: &str,
) {
    let request = create("/", "GET", Some("1.2.3.4"));
    set_attribute(&request, "id", Value::string("42"));
    let attribute = RateLimit::new("api", key, 1, &[]).unwrap().object();

    assert_eq!(
        (Some(expected_key.to_owned()), None),
        keys_at_both_events(attribute, &request)
    );
}

/// The key used at `kernel.controller`, then the one used at
/// `kernel.controller_arguments` with `['42']` for `$id`.
fn keys_at_both_events(
    attribute: Value,
    request: &RequestHandle,
) -> (Option<String>, Option<String>) {
    let (listener, keys) = make_listener_capturing_key();
    let controller = null_controller().with_parameters([Parameter::new("id")]);
    listener
        .on_kernel_controller_attribute(
            &controller_event(attribute.clone(), controller.clone(), request, language()),
            None,
        )
        .unwrap();
    let before = used(&keys);
    listener
        .on_kernel_controller_attribute(
            &arguments_event(
                attribute,
                controller,
                vec![Value::string("42")],
                request,
                language(),
            ),
            None,
        )
        .unwrap();
    (before, used(&keys))
}

/// `$args['id']` of a closure key or condition.
fn id_argument(arguments: &[Value]) -> String {
    let id = arguments[0]
        .as_array()
        .and_then(|a| a.get(&"id".into()))
        .unwrap();
    id.to_php_string().unwrap().to_string_lossy().into_owned()
}

#[rstest]
#[case::expression_reading_args(Expression::object("\"user-\" ~ args[\"id\"]"))]
#[case::closure(Closure::object(|arguments| Value::from(format!("user-{}", id_argument(arguments)))))]
fn testKeyReadingArgumentsIsConsumedOnceTheArgumentsAreResolved(#[case] key: Value) {
    assert_eq!(
        (None, Some("user-42".to_owned())),
        keys_at_both_events(with_key("api", key).object(), &get("/"))
    );
}

/// The language has no method to override in Rust: the names given to
/// `lint()` are the ones that an expression can read before the arguments
/// are resolved.
#[test]
fn testExpressionKeyIsLintedByTheExpressionLanguageThatEvaluatesIt() {
    let names: Vec<&str> = ["args", "request", "this", "other"]
        .into_iter()
        .filter(|name| {
            let keys = Keys::default();
            let factory = StubFactory {
                limiter: Arc::new(StubLimiter(result(4, true, 5))),
                keys: keys.clone(),
            };
            let listener = RateLimitAttributeListener::new(
                Arc::new(RateLimiters(vec![("api".to_owned(), Arc::new(factory))])),
                Some(Arc::new(ExpressionLanguage::new())),
            );
            let key = Expression::object(format!("{name} ? \"k\" : \"k\""));
            listener
                .on_kernel_controller_attribute(
                    &make_controller_event(with_key("api", key).object(), &get("/")),
                    None,
                )
                .unwrap();
            used(&keys).is_some()
        })
        .collect();

    assert_eq!(vec!["request", "this"], names);
}

/// A resolver that no rejected request must call.
struct NeverResolving;

impl ValueResolverInterface for NeverResolving {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface@anonymous"
    }

    fn resolve(&self, _: &RequestHandle, _: &ArgumentMetadata) -> Result<Vec<Value>, Throwable> {
        Err(PhpException::new(
            PhpClass::LogicException,
            "The arguments of a rejected request must not be resolved.",
        )
        .throwable())
    }
}

#[test]
fn testRejectionThroughARealKernelHappensBeforeTheArgumentsAreResolved() {
    let kernel = rejecting_kernel(vec![Arc::new(NeverResolving)]);
    let controller = ok_controller([api()]).with_parameters([Parameter::new("id").typed("string")]);

    let e = handle(&kernel, &request_to("/", controller), MAIN_REQUEST).unwrap_err();

    assert!(instance_of(&*e, TOO_MANY_REQUESTS));
}

#[test]
fn testMethodFilterSkipsNonMatchingMethod() {
    let attribute = RateLimit::new("api", None, 1, &["POST"]).unwrap();
    assert_eq!(None, used_key(attribute, &get("/")));
}

/// `static fn ($args, Request $request) => $request->isMethod($method)`.
fn is_method(method: &'static str) -> Value {
    Closure::object(move |arguments| {
        let request = as_request(&arguments[1]).unwrap();
        Value::Bool(request.with_mut(|r| r.is_method(method)).unwrap())
    })
}

#[rstest]
#[case::is_false(Value::Bool(false), None)]
#[case::is_true(Value::Bool(true), Some("1.2.3.4~/"))]
#[case::closure_evaluating_to_false(is_method("POST"), None)]
#[case::closure_evaluating_to_true(is_method("GET"), Some("1.2.3.4~/"))]
#[case::expression_evaluating_to_false(Expression::object("request.isMethod(\"POST\")"), None)]
#[case::expression_evaluating_to_true(
    Expression::object("request.isMethod(\"GET\")"),
    Some("1.2.3.4~/")
)]
fn testIf(#[case] condition: Value, #[case] expected_key: Option<&str>) {
    let request = create("/", "GET", Some("1.2.3.4"));
    assert_eq!(
        expected_key,
        used_key(api().when(condition), &request).as_deref()
    );
}

#[test]
fn testFalseIfIsEvaluatedBeforeTheLimiterIsLookedUp() {
    accept(
        &RateLimitAttributeListener::new(Arc::new(NoLimiters), None),
        limited("missing").when(Closure::object(|_| Value::Bool(false))),
        &get("/"),
    );
}

#[test]
fn testFalseIfIsEvaluatedBeforeTheKey() {
    let key = Closure::object(|_| panic!("The key must not be evaluated."));
    accept(
        &make_listener(true),
        with_key("api", key).when(Closure::object(|_| Value::Bool(false))),
        &get("/"),
    );
}

#[test]
fn testNonBooleanIfThrows() {
    let message = type_error(api().when(forty_two()));
    assert!(message.contains("must evaluate to a boolean, \"int\" given"));
}

#[test]
fn testNonBooleanIfErrorNamesTheExtendingAttribute() {
    assert_eq!(
        "The value of the \"$if\" option of the \"Symfony\\Component\\HttpKernel\\Tests\\EventListener\\RateLimitExposingHeaders\" attribute must evaluate to a boolean, \"int\" given.",
        type_error(
            RateLimit::new_of_class(EXPOSING, "api", None, 1, &[])
                .unwrap()
                .when(forty_two())
        )
    );
}

#[rstest]
#[case::expression_reading_args(Expression::object("args[\"id\"] != \"0\""))]
#[case::closure(Closure::object(|arguments| Value::Bool("0" != id_argument(arguments))))]
fn testConditionReadingArgumentsIsConsumedOnceTheArgumentsAreResolved(#[case] condition: Value) {
    let request = create("/", "GET", Some("1.2.3.4"));
    assert_eq!(
        (None, Some("1.2.3.4~/".to_owned())),
        keys_at_both_events(api().when(condition).object(), &request),
        "the condition reads the arguments, so it cannot be answered yet"
    );
}

#[test]
fn testConditionNotReadingArgumentsIsConsumedBeforeTheArgumentsAreResolved() {
    let request = create("/", "GET", Some("1.2.3.4"));
    let condition = Expression::object("request.isMethod(\"GET\")");
    assert_eq!(
        (Some("1.2.3.4~/".to_owned()), None),
        keys_at_both_events(api().when(condition).object(), &request),
        "the limit is not consumed a second time"
    );
}

#[test]
fn testStackedConditionalLimitersThroughARealKernelOnlyConsumeTheMatchingOne() {
    let kernel = make_real_kernel(
        &[
            ("anonymous", fixed_window(2)),
            ("authenticated", fixed_window(100)),
        ],
        false,
    );
    let attribute = |limiter: &str, condition: &str| {
        with_key(limiter, Value::string("k"))
            .expose_headers(true)
            .when(Expression::object(condition))
    };
    let handle = |authenticated: bool| {
        let request = request_to(
            "/",
            ok_controller([
                attribute("anonymous", "!request.headers.has(\"Authorization\")"),
                attribute("authenticated", "request.headers.has(\"Authorization\")"),
            ]),
        );
        if authenticated {
            request
                .with_mut(|r| r.headers_mut().set(b"Authorization", "Bearer token", true))
                .unwrap();
        }
        quota(&handle_main(&kernel, &request))
    };

    assert_eq!(expected("2", "1"), handle(false));
    // the other limiter speaks for this request
    assert_eq!(expected("100", "99"), handle(true));
    assert_eq!(expected("2", "0"), handle(false));
}

/// The kernel of a process without `ControllerAttributesListener`.
fn kernel_without_attributes_listener(listener: RateLimitAttributeListener) -> Arc<HttpKernel> {
    let dispatcher = Arc::new(EventDispatcher::new());
    let listener: Arc<dyn Callable> = Arc::new(listener);
    subscribe_unloaded(
        &dispatcher,
        &listener,
        &[
            (KernelEvents::CONTROLLER, "onKernelController", -10000),
            (
                KernelEvents::CONTROLLER_ARGUMENTS,
                "onKernelController",
                -10000,
            ),
            (KernelEvents::RESPONSE, "onKernelResponse", 0),
        ],
    );
    make_http_kernel(dispatcher, None, Vec::new())
}

#[test]
fn testKernelWithoutControllerAttributesListenerConsumesTokens() {
    let kernel = kernel_without_attributes_listener(make_listener(false));
    let key = Expression::object("request.getPathInfo()");
    let request = request_to("/", ok_controller([with_key("api", key)]));

    let e = handle(&kernel, &request, MAIN_REQUEST).unwrap_err();

    assert!(instance_of(&*e, TOO_MANY_REQUESTS));
}

#[test]
fn testKernelWithoutControllerAttributesListenerConsumesTokensOnce() {
    let kernel = kernel_without_attributes_listener(listener_of(vec![(
        "api",
        factory("api", &fixed_window(1)),
    )]));

    for (name, key) in [
        ("key not reading the arguments", Value::string("foo")),
        (
            "key reading the arguments",
            Expression::object("args[\"id\"]"),
        ),
    ] {
        let handle = || {
            let controller = responding(|arguments| {
                Ok(response(
                    arguments[0].to_php_string().unwrap().to_string_lossy(),
                ))
            })
            .with_parameters([Parameter::new("id").typed("string")])
            .with_attributes([with_key("api", key.clone()).object()]);
            let request = request_to("/", controller);
            set_attribute(&request, "id", Value::string("42"));
            handle(&kernel, &request, MAIN_REQUEST)
        };

        assert_eq!(Some("42"), content(&handle().unwrap()).as_deref(), "{name}");
        assert!(
            instance_of(&*handle().unwrap_err(), TOO_MANY_REQUESTS),
            "{name}"
        );
    }
}

#[test]
fn testDefaults() {
    let rl = api();

    assert_eq!(
        (rl.limiter.as_str(), rl.key.is_none(), rl.tokens, rl.methods),
        ("api", true, 1, Vec::<String>::new())
    );
    assert!(!rl.expose_headers);
}

#[test]
fn testTokensMustBePositive() {
    let e = RateLimit::new("api", None, 0, &[]).unwrap_err();
    assert!(instance_of(e.as_ref(), "InvalidArgumentException"));
}

#[test]
fn testInvalidTokensErrorNamesTheExtendingAttribute() {
    let class = "Symfony\\Component\\HttpKernel\\Tests\\Attribute\\ExtendedRateLimit";
    let e = RateLimit::new_of_class(class, "api", None, 0, &[]).unwrap_err();

    assert!(instance_of(e.as_ref(), "InvalidArgumentException"));
    assert_eq!(
        "The \"$tokens\" argument of \"Symfony\\Component\\HttpKernel\\Tests\\Attribute\\ExtendedRateLimit\" must be greater than 0, \"0\" given.",
        message_of(&*e).to_string_lossy()
    );
}

#[test]
fn testMethodsAreNormalized() {
    let rl = RateLimit::new("api", None, 1, &["get", "post"]).unwrap();
    assert_eq!(vec!["GET", "POST", "HEAD"], rl.methods);
}

#[test]
fn testCommaSeparatedMethods() {
    let rl = RateLimit::new("api", None, 1, &["get, POST"]).unwrap();
    assert_eq!(vec!["GET", "POST", "HEAD"], rl.methods);
}
