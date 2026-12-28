//! Port of Symfony\Component\Security\Http\Tests\EventListener\LoginThrottlingListenerTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/EventListener/LoginThrottlingListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::UserBadge;
use php2rs_rustfony_security_http::event::{
    CheckPassportEvent, LoginFailureEvent, LoginSuccessEvent,
};
use php2rs_rustfony_security_http::event_listener::LoginThrottlingListener;
use php2rs_rustfony_security_http::rate_limiter::DefaultLoginRateLimiter;
use rstest::{fixture, rstest};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener, Throwable};
use symfony_http_foundation::rate_limiter::{
    Error as LimiterError, PeekableRequestRateLimiterInterface, RequestRateLimiterInterface,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_rate_limiter::event::rate_limit_exceeded_event::RateLimitExceededEvent;
use symfony_rate_limiter::limiter_interface::State;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use symfony_rate_limiter::storage::storage_interface::StorageInterface;
use symfony_rate_limiter::{Error as StorageError, RateLimit, RateLimiterFactory};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::exception::Class;

use crate::fixtures::DummyAuthenticator;

struct Case {
    request_stack: RequestStack,
    limiter: Arc<DefaultLoginRateLimiter>,
    listener: LoginThrottlingListener,
}

/// A fixed window of `limit` hits a minute, in memory.
fn factory(limit: i64) -> RateLimiterFactory {
    let config: PhpArray = [
        ("id", Value::from("login")),
        ("policy", Value::from("fixed_window")),
        ("limit", Value::Int(limit)),
        ("interval", Value::from("1 minute")),
    ]
    .into_iter()
    .collect();

    RateLimiterFactory::new(&config, Arc::new(InMemoryStorage::new())).unwrap()
}

/// `createLimiter()`.
fn create_limiter() -> Arc<DefaultLoginRateLimiter> {
    Arc::new(
        DefaultLoginRateLimiter::new(Arc::new(factory(6)), Arc::new(factory(3)), "$3cre7").unwrap(),
    )
}

/// `setUp()`.
#[fixture]
fn case() -> Case {
    let request_stack = RequestStack::new([]);
    let limiter = create_limiter();

    Case {
        listener: LoginThrottlingListener::new(request_stack.clone(), limiter.clone(), false, None),
        request_stack,
        limiter,
    }
}

/// `createPassport($username)`.
fn create_passport(username: &str) -> Passport {
    Passport::self_validating(
        UserBadge::new(username, None, None, None).unwrap(),
        Vec::new(),
    )
}

/// `createRequest($ip = '192.168.1.0')`.
fn create_request() -> Handle<Request> {
    create_request_from("192.168.1.0")
}

/// `createRequest($ip)`.
fn create_request_from(ip: &str) -> Handle<Request> {
    let mut request = Request::default();
    request.server_mut().set("REMOTE_ADDR", Value::from(ip));

    Handle::new(request)
}

/// `checkPassport()` of `listener` with a `CheckPassportEvent`.
fn check_passport(
    listener: &LoginThrottlingListener,
    passport: &Passport,
) -> Result<(), Throwable> {
    let mut event = CheckPassportEvent::new(DummyAuthenticator::shared(), passport.clone());
    listener.check_passport(&mut event, None)
}

impl Case {
    /// `checkPassport()` on the listener of `setUp()`, which must pass.
    fn check(&self, passport: &Passport) {
        check_passport(&self.listener, passport).unwrap();
    }

    /// `createLoginFailedEvent($passport)`.
    fn on_failed_login(&self, passport: &Passport) {
        self.fail(&self.listener, Some(passport));
    }

    /// `onFailedLogin()` of `listener`.
    fn fail(&self, listener: &LoginThrottlingListener, passport: Option<&Passport>) {
        let mut event = LoginFailureEvent::new(
            Error::new(Class::Authentication, ""),
            DummyAuthenticator::shared(),
            self.request_stack.get_current_request().unwrap(),
            None,
            "main",
            passport.cloned(),
        );
        listener.on_failed_login(&mut event).unwrap();
    }

    /// `createLoginSuccessEvent($passport)`.
    fn on_successful_login(&self, listener: &LoginThrottlingListener, passport: &Passport) {
        let mut event = LoginSuccessEvent::new(
            DummyAuthenticator::shared(),
            passport.clone(),
            NullToken::new_ref(),
            self.request_stack.get_current_request().unwrap(),
            None,
            "main",
            None,
        );
        listener.on_successful_login(&mut event).unwrap();
    }

    /// `expectException(TooManyLoginAttemptsAuthenticationException::class)`.
    fn assert_too_many_login_attempts(&self, passport: &Passport) {
        assert_too_many_login_attempts(&self.listener, passport);
    }

    /// `new LoginThrottlingListener($this->requestStack, $this->limiter,
    /// $stateless)`.
    fn with_stateless(mut self, stateless: bool) -> Self {
        self.listener = LoginThrottlingListener::new(
            self.request_stack.clone(),
            self.limiter.clone(),
            stateless,
            None,
        );
        self
    }

    /// The first three passports are checked, the fourth is one too many.
    fn assert_share_the_limit(&self, usernames: [&str; 3], last: &str) {
        self.request_stack.push(create_request());

        for username in usernames {
            self.check(&create_passport(username));
        }

        self.assert_too_many_login_attempts(&create_passport(last));
    }
}

/// `expectException(TooManyLoginAttemptsAuthenticationException::class)`;
/// gives its threshold.
fn assert_too_many_login_attempts(
    listener: &LoginThrottlingListener,
    passport: &Passport,
) -> Option<i64> {
    let Err(e) = check_passport(listener, passport) else {
        panic!("TooManyLoginAttemptsAuthenticationException expected");
    };
    let Some(Class::TooManyLoginAttempts(threshold)) = e.downcast_ref::<Error>().map(|e| &e.class)
    else {
        panic!("{e}");
    };
    *threshold
}

#[rstest]
fn testPreventsLoginWhenOverLocalThreshold(case: Case) {
    let passport = create_passport("wouter");
    case.request_stack.push(create_request());

    for _ in 0..3 {
        case.check(&passport);
        case.on_failed_login(&passport);
    }

    case.assert_too_many_login_attempts(&passport);
}

#[rstest]
fn testPreventsLoginWithMultipleCase(case: Case) {
    let passports = [
        create_passport("wouter"),
        create_passport("Wouter"),
        create_passport("wOuter"),
    ];
    case.request_stack.push(create_request());

    for passport in &passports {
        case.check(passport);
        case.on_failed_login(passport);
    }

    case.assert_too_many_login_attempts(&passports[0]);
}

#[rstest]
fn testPreventsLoginWhenOverGlobalThreshold(case: Case) {
    let passports = [create_passport("wouter"), create_passport("ryan")];
    case.request_stack.push(create_request());

    for i in 0..6 {
        case.check(&passports[i % 2]);
        case.on_failed_login(&passports[i % 2]);
    }

    case.assert_too_many_login_attempts(&passports[0]);
}

#[rstest]
#[case::stateful(false)]
#[case::stateless(true)]
fn testSuccessfulLoginResetsThrottling(case: Case, #[case] stateless: bool) {
    let case = case.with_stateless(stateless);
    let passport = create_passport("wouter");
    case.request_stack.push(create_request());

    for _ in 0..2 {
        case.check(&passport);
        case.on_failed_login(&passport);
    }

    case.check(&passport);
    case.on_successful_login(&case.listener, &passport);

    for _ in 0..3 {
        case.check(&passport);
        case.on_failed_login(&passport);
    }

    case.assert_too_many_login_attempts(&passport);
}

/// `$this->createMock(PeekableRequestRateLimiterInterface::class)`: `peek`
/// returns an untouched window; the calls are counted.
#[derive(Default)]
struct MockPeekableLimiter {
    peeks: AtomicUsize,
    consumes: AtomicUsize,
    resets: AtomicUsize,
}

impl RequestRateLimiterInterface for MockPeekableLimiter {
    fn consume(&self, _request: &mut Request) -> Result<RateLimit, LimiterError> {
        self.consumes.fetch_add(1, Ordering::SeqCst);
        Ok(RateLimit::new(3, DateTimeImmutable::now(), true, 3))
    }

    fn reset(&self, _request: &mut Request) -> Result<(), LimiterError> {
        self.resets.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn as_peekable(&self) -> Option<&dyn PeekableRequestRateLimiterInterface> {
        Some(self)
    }
}

impl PeekableRequestRateLimiterInterface for MockPeekableLimiter {
    fn peek(&self, _request: &mut Request) -> Result<RateLimit, LimiterError> {
        self.peeks.fetch_add(1, Ordering::SeqCst);
        Ok(RateLimit::new(3, DateTimeImmutable::now(), true, 3))
    }
}

#[rstest]
fn testSuccessfulLoginDoesNotResetUntouchedPeekableLimiter(case: Case) {
    let passport = create_passport("wouter");
    case.request_stack.push(create_request());

    let limiter = Arc::new(MockPeekableLimiter::default());
    let listener =
        LoginThrottlingListener::new(case.request_stack.clone(), limiter.clone(), true, None);
    check_passport(&listener, &passport).unwrap();
    case.on_successful_login(&listener, &passport);

    assert_eq!(
        (
            limiter.peeks.load(Ordering::SeqCst),
            limiter.consumes.load(Ordering::SeqCst),
            limiter.resets.load(Ordering::SeqCst)
        ),
        (1, 0, 0)
    );
}

#[rstest]
#[case::stateful(false)]
#[case::stateless(true)]
fn testSuccessfulLoginKeepsTheGlobalLimit(case: Case, #[case] stateless: bool) {
    let case = case.with_stateless(stateless);
    case.request_stack.push(create_request());

    // The global limit is 6 and the local one 3, so failing on four
    // different usernames only brings the global limit close to its
    // threshold, leaving two attempts.
    for username in ["a", "b", "c", "d"] {
        let passport = create_passport(username);
        case.check(&passport);
        case.on_failed_login(&passport);
    }

    let passport = create_passport("e");
    case.check(&passport);
    case.on_successful_login(&case.listener, &passport);

    for username in ["f", "g"] {
        let passport = create_passport(username);
        case.check(&passport);
        case.on_failed_login(&passport);
    }

    case.assert_too_many_login_attempts(&create_passport("h"));
}

/// `$this->createMock(RequestRateLimiterInterface::class)`: `consume()`
/// refuses until a minute later.
#[derive(Default)]
struct MockRefusingLimiter {
    consumes: AtomicUsize,
}

impl RequestRateLimiterInterface for MockRefusingLimiter {
    fn consume(&self, _request: &mut Request) -> Result<RateLimit, LimiterError> {
        self.consumes.fetch_add(1, Ordering::SeqCst);
        let retry_after = DateTimeImmutable::new("@1729990841", None).unwrap();
        Ok(RateLimit::new(0, retry_after, false, 3))
    }

    fn reset(&self, _request: &mut Request) -> Result<(), LimiterError> {
        Ok(())
    }
}

#[rstest]
fn testThresholdDoesNotCountTheRoundingOfTheRetryInstant(case: Case) {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(1_729_990_780.75);

    case.request_stack.push(create_request());

    let limiter = Arc::new(MockRefusingLimiter::default());
    let listener = LoginThrottlingListener::new(case.request_stack, limiter.clone(), true, None);

    let threshold = assert_too_many_login_attempts(&listener, &create_passport("wouter"));

    assert_eq!(Some(1), threshold);
    assert_eq!(1, limiter.consumes.load(Ordering::SeqCst));
}

#[rstest]
fn testPreventsLoginWithInvisibleOrControlCharactersCombiningMarksOrSpaces(case: Case) {
    case.assert_share_the_limit(
        ["wou\u{200B}ter", "wo\u{301}u\u{20DD}ter", " wou\u{1}ter "],
        "wouter",
    );
}

#[rstest]
fn testPreventsLoginWithAccentsOrCompatibilityForms(case: Case) {
    case.assert_share_the_limit(["wóuter", "ⓦouter", "ｗｏｕｔｅｒ"], "wouter");
}

#[rstest]
fn testPreventsLoginWithCaseFoldedVariants(case: Case) {
    case.assert_share_the_limit(["straße", "STRAẞE", "Strasse"], "strasse");
}

#[rstest]
fn testAttemptsAreCountedBeforeTheirCredentialsAreChecked(case: Case) {
    // The local limit is 3, and none of these concurrent attempts has failed yet
    case.assert_share_the_limit(["wouter"; 3], "wouter");
}

#[rstest]
fn testSuccessfulLoginsDoNotUseTheGlobalLimit(case: Case) {
    case.request_stack.push(create_request());

    // The global limit is 6
    for i in 0..10 {
        let passport = create_passport(&format!("user{i}"));
        case.check(&passport);
        case.on_successful_login(&case.listener, &passport);
    }
}

#[rstest]
fn testFailuresBeforeThePassportCheckAreCounted(case: Case) {
    case.request_stack.push(create_request());

    for _ in 0..6 {
        case.fail(&case.listener, None);
    }

    case.assert_too_many_login_attempts(&create_passport("wouter"));
}

/// A storage that counts its writes.
#[derive(Default)]
struct CountingStorage {
    writes: AtomicUsize,
    storage: InMemoryStorage,
}

impl StorageInterface for CountingStorage {
    fn save(&self, limiter_state: &State) -> Result<(), StorageError> {
        self.writes.fetch_add(1, Ordering::SeqCst);
        self.storage.save(limiter_state)
    }

    fn fetch(&self, limiter_state_id: &str) -> Result<Option<State>, StorageError> {
        self.storage.fetch(limiter_state_id)
    }

    fn delete(&self, limiter_state_id: &str) -> Result<(), StorageError> {
        self.writes.fetch_add(1, Ordering::SeqCst);
        self.storage.delete(limiter_state_id)
    }
}

#[rstest]
fn testStatelessSuccessfulLoginDoesNotWriteToTheStorageInAnUntouchedWindow(case: Case) {
    let storage = Arc::new(CountingStorage::default());
    let factory = |limit: i64| {
        let config = php_array![
            "id" => "login",
            "policy" => "fixed_window",
            "interval" => "1 minute",
            "limit" => limit,
        ];
        Arc::new(RateLimiterFactory::new(&config, storage.clone()).unwrap())
    };
    let limiter = DefaultLoginRateLimiter::new(factory(6), factory(3), "$3cre7").unwrap();

    case.request_stack.push(create_request());
    let passport = create_passport("wouter");

    let listener =
        LoginThrottlingListener::new(case.request_stack.clone(), Arc::new(limiter), true, None);
    check_passport(&listener, &passport).unwrap();
    case.on_successful_login(&listener, &passport);

    assert_eq!(0, storage.writes.load(Ordering::SeqCst));
}

#[rstest]
fn testStatelessAttemptsAreCountedBeforeTheirCredentialsAreCheckedAfterAFailure(case: Case) {
    let case = case.with_stateless(true);
    case.request_stack.push(create_request());
    let passport = create_passport("wouter");

    case.check(&passport);
    case.on_failed_login(&passport);

    // The local limit is 3, and none of these concurrent attempts has failed yet
    for _ in 0..2 {
        case.check(&passport);
    }

    case.assert_too_many_login_attempts(&passport);
}

#[rstest]
fn testStatelessBurstGetsOneAttemptWhenOneTokenIsFreed(case: Case) {
    // #[Group('time-sensitive')]
    let _clock = php2rs_compatibility_tools::value::clock::mock(
        php2rs_compatibility_tools::value::clock::time(),
    );

    let factory = |limit: i64| {
        let config = php_array![
            "id" => "login",
            "policy" => "token_bucket",
            "limit" => limit,
            "rate" => php_array!["interval" => "1 minute"],
        ];
        Arc::new(RateLimiterFactory::new(&config, Arc::new(InMemoryStorage::new())).unwrap())
    };
    let limiter = DefaultLoginRateLimiter::new(factory(6), factory(3), "$3cre7").unwrap();
    let listener =
        LoginThrottlingListener::new(case.request_stack.clone(), Arc::new(limiter), true, None);

    case.request_stack.push(create_request());
    let passport = create_passport("wouter");

    for _ in 0..3 {
        check_passport(&listener, &passport).unwrap();
        case.fail(&listener, Some(&passport));
    }

    php2rs_compatibility_tools::value::clock::sleep(60);

    // A single token is back, and none of these concurrent attempts has failed yet
    check_passport(&listener, &passport).unwrap();

    assert_too_many_login_attempts(&listener, &passport);
}

#[rstest]
fn testPreventsLoginWithoutClientIp(case: Case) {
    case.request_stack.push(Handle::new(Request::default()));
    let passport = create_passport("wouter");

    for _ in 0..3 {
        case.check(&passport);
    }

    case.assert_too_many_login_attempts(&passport);
}

#[rstest]
fn testPreventsLoginFromTheSameIpv6Network(case: Case) {
    let passport = create_passport("wouter");

    for ip in ["2001:db8:1:2::1", "2001:db8:1:2::2", "2001:db8:1:2:a:b:c:d"] {
        case.request_stack.push(create_request_from(ip));
        case.check(&passport);
        case.request_stack.pop();
    }

    case.request_stack
        .push(create_request_from("2001:db8:1:2:ffff:ffff:ffff:ffff"));

    case.assert_too_many_login_attempts(&passport);
}

#[rstest]
fn testDoesNotShareTheLimitWithOtherIpv6NetworksOrIpv4MappedAddresses(case: Case) {
    let passport = create_passport("wouter");

    for ip in [
        "2001:db8:1:2::1",
        "2001:db8:1:3::1",
        "::ffff:192.0.2.1",
        "::ffff:192.0.2.2",
    ] {
        case.request_stack.push(create_request_from(ip));
        for _ in 0..3 {
            case.check(&passport);
        }
        case.request_stack.pop();
    }
}

/// What a dispatcher's `RateLimitExceededEvent` listener keeps.
type Dispatched = Arc<Mutex<Vec<(RateLimit, Option<String>, Option<String>)>>>;

/// A dispatcher whose `RateLimitExceededEvent` listener keeps the events.
fn rate_limit_dispatcher() -> (EventDispatcher, Dispatched) {
    let events = Dispatched::default();
    let record = Arc::clone(&events);
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_listener(
            RateLimitExceededEvent::CLASS,
            Listener::closure(move |event, _, _| {
                let event = event.downcast_mut::<RateLimitExceededEvent>().unwrap();
                record.lock().unwrap().push((
                    event.get_rate_limit().clone(),
                    event.get_limiter_name().map(str::to_owned),
                    event.get_key().map(str::to_owned),
                ));
                Ok(())
            }),
            0,
        )
        .unwrap();
    (dispatcher, events)
}

/// `checkPassport($event, CheckPassportEvent::class, $dispatcher)`.
fn check_passport_with(
    listener: &LoginThrottlingListener,
    passport: &Passport,
    dispatcher: &EventDispatcher,
) -> Result<(), Throwable> {
    let mut event = CheckPassportEvent::new(DummyAuthenticator::shared(), passport.clone());
    listener.check_passport(&mut event, Some(dispatcher))
}

fn is_too_many_login_attempts(result: &Result<(), Throwable>) -> bool {
    result.as_ref().is_err_and(|e| {
        e.downcast_ref::<Error>()
            .is_some_and(|e| matches!(e.class, Class::TooManyLoginAttempts(_)))
    })
}

#[rstest]
fn testDispatchesRateLimitExceededEventWhenThrottled(case: Case) {
    let passport = create_passport("wouter");

    case.request_stack.push(create_request());

    let (dispatcher, dispatched) = rate_limit_dispatcher();

    let listener = LoginThrottlingListener::new(
        case.request_stack.clone(),
        create_limiter(),
        true,
        Some("security.login_throttling.main.limiter".to_owned()),
    );

    for _ in 0..3 {
        check_passport_with(&listener, &passport, &dispatcher).unwrap();
        case.fail(&listener, Some(&passport));
    }

    assert!(is_too_many_login_attempts(&check_passport_with(
        &listener,
        &passport,
        &dispatcher
    )));

    let dispatched = dispatched.lock().unwrap();
    let (rate_limit, limiter_name, key) = dispatched.last().unwrap();
    assert_eq!(
        Some("security.login_throttling.main.limiter"),
        limiter_name.as_deref()
    );
    assert_eq!(None, *key);
    assert!(!rate_limit.is_accepted());
    assert_eq!(0, rate_limit.get_remaining_tokens());
    assert_eq!(3, rate_limit.get_limit());
}

#[rstest]
fn testDispatchesTheRateLimitOfANonPeekableLimiter(case: Case) {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(1_729_990_780.75);

    case.request_stack.push(create_request());

    let limiter = Arc::new(MockRefusingLimiter::default());
    let (dispatcher, dispatched) = rate_limit_dispatcher();

    let listener = LoginThrottlingListener::new(
        case.request_stack,
        limiter.clone(),
        true,
        Some("app.rate_limiter".to_owned()),
    );

    assert!(is_too_many_login_attempts(&check_passport_with(
        &listener,
        &create_passport("wouter"),
        &dispatcher
    )));

    assert_eq!(1, limiter.consumes.load(Ordering::SeqCst));
    let retry_after = DateTimeImmutable::new("@1729990841", None).unwrap();
    assert_eq!(
        vec![(
            RateLimit::new(0, retry_after, false, 3),
            Some("app.rate_limiter".to_owned()),
            None
        )],
        *dispatched.lock().unwrap()
    );
}

#[rstest]
fn testAcceptedDoesNotDispatchRateLimitExceededEvent(case: Case) {
    case.request_stack.push(create_request());

    let (dispatcher, dispatched) = rate_limit_dispatcher();
    let listener = LoginThrottlingListener::new(case.request_stack, create_limiter(), true, None);

    check_passport_with(&listener, &create_passport("wouter"), &dispatcher).unwrap();

    assert_eq!(0, dispatched.lock().unwrap().len());
}
