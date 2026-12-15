//! Port of Symfony\Component\Security\Http\Tests\EventListener\LoginThrottlingListenerTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Tests/EventListener/LoginThrottlingListenerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_date::DateTimeImmutable;
use php_value::{Handle, PhpArray, Value};
use rstest::{fixture, rstest};
use symfony_event_dispatcher::Throwable;
use symfony_http_foundation::rate_limiter::{
    Error as LimiterError, PeekableRequestRateLimiterInterface, RequestRateLimiterInterface,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use symfony_rate_limiter::{RateLimit, RateLimiterFactory};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::exception::Class;
use symfony_security_http::authenticator::passport::Passport;
use symfony_security_http::authenticator::passport::badge::UserBadge;
use symfony_security_http::event::{CheckPassportEvent, LoginFailureEvent, LoginSuccessEvent};
use symfony_security_http::event_listener::LoginThrottlingListener;
use symfony_security_http::rate_limiter::DefaultLoginRateLimiter;

use crate::fixtures::DummyAuthenticator;

struct Case {
    request_stack: RequestStack,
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

/// `setUp()`.
#[fixture]
fn case() -> Case {
    let request_stack = RequestStack::new([]);
    let limiter =
        DefaultLoginRateLimiter::new(Arc::new(factory(6)), Arc::new(factory(3)), "$3cre7").unwrap();

    Case {
        listener: LoginThrottlingListener::new(request_stack.clone(), Arc::new(limiter)),
        request_stack,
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
    let mut request = Request::default();
    request
        .server_mut()
        .set("REMOTE_ADDR", Value::from("192.168.1.0"));

    Handle::new(request)
}

/// `checkPassport()` of `listener` with a `CheckPassportEvent`.
fn check_passport(
    listener: &LoginThrottlingListener,
    passport: &Passport,
) -> Result<(), Throwable> {
    let mut event = CheckPassportEvent::new(DummyAuthenticator::shared(), passport.clone());
    listener.check_passport(&mut event)
}

impl Case {
    /// `checkPassport()` on the listener of `setUp()`, which must pass.
    fn check(&self, passport: &Passport) {
        check_passport(&self.listener, passport).unwrap();
    }

    /// `createLoginFailedEvent($passport)`.
    fn on_failed_login(&self, passport: &Passport) {
        let mut event = LoginFailureEvent::new(
            Error::new(Class::Authentication, ""),
            DummyAuthenticator::shared(),
            self.request_stack.get_current_request().unwrap(),
            None,
            "main",
            Some(passport.clone()),
        );
        self.listener.on_failed_login(&mut event).unwrap();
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
        let Err(e) = check_passport(&self.listener, passport) else {
            panic!("TooManyLoginAttemptsAuthenticationException expected");
        };
        assert!(
            matches!(
                e.downcast_ref::<Error>().map(|e| &e.class),
                Some(Class::TooManyLoginAttempts(_))
            ),
            "{e}"
        );
    }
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
fn testSuccessfulLoginResetsThrottling(case: Case) {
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
    resets: AtomicUsize,
}

impl RequestRateLimiterInterface for MockPeekableLimiter {
    fn consume(&self, _request: &mut Request) -> Result<RateLimit, LimiterError> {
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
    let listener = LoginThrottlingListener::new(case.request_stack.clone(), limiter.clone());
    check_passport(&listener, &passport).unwrap();
    case.on_successful_login(&listener, &passport);

    assert_eq!(
        (
            limiter.peeks.load(Ordering::SeqCst),
            limiter.resets.load(Ordering::SeqCst)
        ),
        (1, 0)
    );
}

#[rstest]
fn testSuccessfulLoginKeepsTheGlobalLimit(case: Case) {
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
