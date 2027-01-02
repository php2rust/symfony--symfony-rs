//! Port of `Tests/Authenticator/Debug/TraceableAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/Debug/TraceableAuthenticatorTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::debug::{
    TraceableAuthenticator, UnsupportedReasons,
};
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::{UserBadge, user_badge};
use php2rs_rustfony_security_http::security_request_attributes::SecurityRequestAttributes;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable, message_of};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::exception::Class;

use crate::common::request;

const MOCK_CLASS: &str = "Mock_AuthenticatorInterface";

/// `createMock(AuthenticatorInterface::class)`: `supports()` and
/// `authenticate()` each expected once.
struct MockAuthenticator {
    supports: bool,
    passport: Option<Passport>,
    supports_calls: AtomicUsize,
    authenticate_calls: AtomicUsize,
    /// `willReturnCallback()` of `supports()`.
    callback: Option<Callback>,
}

type Callback = Box<dyn Fn(&RequestHandle) -> Result<bool, Throwable> + Send + Sync>;

/// `createStub(AuthenticatorInterface::class)` whose `supports()` is the
/// callback.
fn stub(
    callback: impl Fn(&RequestHandle) -> Result<bool, Throwable> + Send + Sync + 'static,
) -> TraceableAuthenticator {
    TraceableAuthenticator::new(Arc::new(MockAuthenticator {
        supports: false,
        passport: None,
        supports_calls: AtomicUsize::new(0),
        authenticate_calls: AtomicUsize::new(0),
        callback: Some(Box::new(callback)),
    }))
}

fn add_reason(request: &RequestHandle) {
    request.with(|r| UnsupportedReasons::add_to(r, || "the moon is not full".to_owned()));
}

fn has_collector(request: &RequestHandle) -> bool {
    request.with(|r| {
        r.attributes()
            .has(SecurityRequestAttributes::UNSUPPORTED_REASONS)
    })
}

impl MockAuthenticator {
    fn new(supports: bool, passport: Option<Passport>) -> Arc<Self> {
        Arc::new(Self {
            supports,
            passport,
            supports_calls: AtomicUsize::new(0),
            authenticate_calls: AtomicUsize::new(0),
            callback: None,
        })
    }
}

impl AuthenticatorInterface for MockAuthenticator {
    fn class(&self) -> &str {
        MOCK_CLASS
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        self.supports_calls.fetch_add(1, Ordering::SeqCst);
        if let Some(callback) = &self.callback {
            return callback(request).map(Some);
        }
        Ok(Some(self.supports))
    }

    fn authenticate(&self, _request: &RequestHandle) -> Result<Passport, Throwable> {
        self.authenticate_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.passport.clone().unwrap())
    }

    fn create_token(
        &self,
        _passport: &mut Passport,
        _firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        unreachable!("not expected")
    }

    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        _token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        unreachable!("not expected")
    }

    fn on_authentication_failure(
        &self,
        _request: &RequestHandle,
        _exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        unreachable!("not expected")
    }
}

/// `assertSame($passport, $other)`: the same user badge.
fn same_passport(passport: &Passport, other: &Passport) -> bool {
    let badge = passport.badge::<UserBadge>(user_badge::CLASS).unwrap();
    let other = other.badge::<UserBadge>(user_badge::CLASS).unwrap();
    Arc::ptr_eq(&badge, &other)
}

#[test]
fn testGetInfo() {
    let request = request();
    let passport = Passport::self_validating(
        UserBadge::with_loader("robin", |_, _| Ok(None)).unwrap(),
        Vec::new(),
    );
    let authenticator = MockAuthenticator::new(true, Some(passport.clone()));

    let traceable = TraceableAuthenticator::new(authenticator.clone());
    assert_eq!(Some(true), traceable.supports(&request).unwrap());
    assert!(same_passport(
        &passport,
        &traceable.authenticate(&request).unwrap()
    ));
    assert!(same_passport(
        &passport,
        &traceable.get_info().passport.unwrap()
    ));
    assert_eq!(1, authenticator.supports_calls.load(Ordering::SeqCst));
    assert_eq!(1, authenticator.authenticate_calls.load(Ordering::SeqCst));
}

#[test]
fn testGetInfoWithoutAuth() {
    let request = request();
    let authenticator = MockAuthenticator::new(false, None);

    let traceable = TraceableAuthenticator::new(authenticator.clone());
    assert_eq!(Some(false), traceable.supports(&request).unwrap());
    let info = traceable.get_info();
    assert!(info.passport.is_none());
    assert_eq!(Vec::<(String, bool)>::new(), info.badges);
    assert_eq!(1, authenticator.supports_calls.load(Ordering::SeqCst));
}

const NO_REASON: Vec<String> = Vec::new();

#[test]
fn testUnsupportedReasonsAreCollected() {
    let request = request();

    let traceable = stub(|request| {
        add_reason(request);

        Ok(false)
    });

    assert_eq!(Some(false), traceable.supports(&request).unwrap());
    assert_eq!(
        vec!["the moon is not full"],
        traceable.get_info().unsupported_reasons
    );
    assert!(!has_collector(&request));
}

#[test]
fn testUnsupportedReasonsAreEmptyWhenTheAuthenticatorGivesNone() {
    let request = request();

    let traceable = stub(|_| Ok(false));
    assert_eq!(NO_REASON, traceable.get_info().unsupported_reasons);

    assert_eq!(Some(false), traceable.supports(&request).unwrap());
    assert_eq!(NO_REASON, traceable.get_info().unsupported_reasons);
    assert!(!has_collector(&request));
}

#[test]
fn testUnsupportedReasonsAreResetOnEachCall() {
    let request = request();
    let calls = AtomicUsize::new(0);

    let traceable = stub(move |request| {
        if calls.fetch_add(1, Ordering::SeqCst) == 0 {
            add_reason(request);

            return Ok(false);
        }

        Ok(true)
    });

    traceable.supports(&request).unwrap();
    assert_eq!(
        vec!["the moon is not full"],
        traceable.get_info().unsupported_reasons
    );

    assert_eq!(Some(true), traceable.supports(&request).unwrap());
    assert_eq!(NO_REASON, traceable.get_info().unsupported_reasons);
}

#[test]
fn testTheCollectorIsRemovedFromTheRequestWhenSupportsThrows() {
    let request = request();

    let traceable =
        stub(|_| Err(PhpException::new(PhpClass::RuntimeException, "boom").throwable()));

    let e = traceable.supports(&request).unwrap_err();
    assert_eq!("boom", message_of(&*e).to_string_lossy());

    assert!(!has_collector(&request));
}

#[test]
fn testTheCollectorIsOnlyPresentDuringSupports() {
    let request = request();
    let seen = Arc::new(Mutex::new(Value::Null));

    let sink = Arc::clone(&seen);
    let traceable = stub(move |request| {
        *sink.lock().unwrap() = request.with(|r| {
            r.attributes()
                .get(SecurityRequestAttributes::UNSUPPORTED_REASONS, Value::Null)
        });

        Ok(true)
    });

    assert!(!has_collector(&request));
    traceable.supports(&request).unwrap();
    assert!(
        seen.lock()
            .unwrap()
            .as_object()
            .unwrap()
            .downcast_ref::<UnsupportedReasons>()
            .is_some()
    );
    assert!(!has_collector(&request));
}

/// `createStub(AuthenticatorInterface::class)` whose `supports()` answers
/// `true` the first time and `false` the second time.
struct SupportsOnce {
    supports_calls: AtomicUsize,
    passport: Passport,
}

impl AuthenticatorInterface for SupportsOnce {
    fn class(&self) -> &str {
        MOCK_CLASS
    }

    fn supports(&self, _request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(Some(
            self.supports_calls.fetch_add(1, Ordering::SeqCst) == 0,
        ))
    }

    fn authenticate(&self, _request: &RequestHandle) -> Result<Passport, Throwable> {
        Ok(self.passport.clone())
    }

    fn create_token(
        &self,
        _passport: &mut Passport,
        _firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        unreachable!("not expected")
    }

    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        _token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        unreachable!("not expected")
    }

    fn on_authentication_failure(
        &self,
        _request: &RequestHandle,
        _exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }
}

#[test]
fn testGetInfoForgetsThePreviousRequest() {
    let passport = Passport::self_validating(
        UserBadge::with_loader("robin", |_, _| Ok(None)).unwrap(),
        Vec::new(),
    );
    let traceable = TraceableAuthenticator::new(Arc::new(SupportsOnce {
        supports_calls: AtomicUsize::new(0),
        passport,
    }));
    let first = request();
    traceable.supports(&first).unwrap();
    traceable.authenticate(&first).unwrap();
    let exception = Error::new(Class::BadCredentials, "");
    traceable
        .on_authentication_failure(&first, &exception)
        .unwrap();

    let info = traceable.get_info();
    assert_eq!(Some(false), info.authenticated);
    assert!(info.exception.unwrap().is_a("BadCredentialsException"));

    traceable.supports(&request()).unwrap();
    let info = traceable.get_info();

    assert_eq!(Some(false), info.supports);
    assert!(info.passport.is_none());
    assert_eq!(None, info.duration);
    assert_eq!(None, info.authenticated);
    assert_eq!(Vec::<(String, bool)>::new(), info.badges);
    assert!(info.exception.is_none());
}
