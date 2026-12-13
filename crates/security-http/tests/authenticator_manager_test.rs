//! Port of `Tests/Authentication/AuthenticatorManagerTest.php`: the tests
//! up to the choice of authenticators. The others run an authenticator
//! (`executeAuthenticator()`, passports, login events), which is not
//! ported.
//!
//! Upstream: symfony/security-http Tests/Authentication/AuthenticatorManagerTest.php Tests/Fixtures/DummySupportsAuthenticator.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::object::StdClass;
use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_event_dispatcher::EventDispatcher;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable, instance_of, message_of};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::storage::TokenStorage;
use symfony_security_http::authentication::{
    AuthenticatorInterface, AuthenticatorManager, AuthenticatorManagerInterface,
    AuthenticatorObject, ExposeSecurityLevel,
};
use symfony_security_http::authenticator::passport::Passport;

use crate::common::request;

const DUMMY_SUPPORTS_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\DummySupportsAuthenticator";

/// `class DummySupportsAuthenticator`, counting `supports()` calls.
struct DummySupportsAuthenticator {
    supports: Option<bool>,
    calls: AtomicUsize,
}

impl AuthenticatorInterface for DummySupportsAuthenticator {
    fn class(&self) -> &str {
        DUMMY_SUPPORTS_AUTHENTICATOR
    }

    fn supports(&self, _request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.supports)
    }

    fn authenticate(&self, _request: &RequestHandle) -> Result<Passport, Throwable> {
        Err(no_return("authenticate", "Passport"))
    }

    fn create_token(
        &self,
        _passport: &mut Passport,
        _firewall_name: &str,
    ) -> Result<TokenRef, Throwable> {
        Err(no_return("createToken", "TokenInterface"))
    }

    fn on_authentication_success(
        &self,
        _request: &RequestHandle,
        _token: &TokenRef,
        _firewall_name: &str,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }

    fn on_authentication_failure(
        &self,
        _request: &RequestHandle,
        _exception: &Error,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        Ok(None)
    }
}

/// The `TypeError` PHP throws when a method with an empty body returns.
fn no_return(method: &str, class: &str) -> Throwable {
    PhpException::new(
        PhpClass::TypeError,
        format!("{DUMMY_SUPPORTS_AUTHENTICATOR}::{method}(): Return value must be of type {class}, none returned"),
    )
    .throwable()
}

fn create_dummy_supports_authenticator(supports: Option<bool>) -> Arc<DummySupportsAuthenticator> {
    Arc::new(DummySupportsAuthenticator {
        supports,
        calls: AtomicUsize::new(0),
    })
}

fn value(authenticator: &Arc<DummySupportsAuthenticator>) -> Value {
    let authenticator: Arc<dyn AuthenticatorInterface> = authenticator.clone();
    AuthenticatorObject::value(&authenticator)
}

fn create_manager(authenticators: Vec<Value>) -> AuthenticatorManager {
    AuthenticatorManager::new(
        authenticators,
        Arc::new(TokenStorage::new()),
        Arc::new(EventDispatcher::new()),
        "main",
        None,
        ExposeSecurityLevel::None,
        Vec::new(),
    )
}

#[rstest]
#[case::lazy_lazy(&[None, None], None)]
#[case::lazy_unsupported(&[None, Some(false)], None)]
#[case::lazy_supported(&[None, Some(true)], Some(true))]
#[case::supported_unsupported(&[Some(true), Some(false)], Some(true))]
#[case::unsupported_unsupported(&[Some(false), Some(false)], Some(false))]
#[case::none(&[], Some(false))]
fn testSupports(#[case] supports: &[Option<bool>], #[case] result: Option<bool>) {
    let authenticators = supports
        .iter()
        .map(|s| value(&create_dummy_supports_authenticator(*s)))
        .collect();
    let manager = create_manager(authenticators);

    assert_eq!(result, manager.supports(&request()).unwrap());
}

#[test]
fn testSupportsInvalidAuthenticator() {
    let manager = create_manager(vec![StdClass::object(PhpArray::new())]);

    let e = manager.supports(&request()).unwrap_err();
    assert!(instance_of(&*e, "InvalidArgumentException"));
    assert_eq!(
        "Authenticator \"stdClass\" must implement \"Symfony\\Component\\Security\\Http\\Authenticator\\AuthenticatorInterface\".",
        message_of(&*e).to_string_lossy()
    );
}

#[test]
fn testSupportCheckedUponRequestAuthentication() {
    // the attribute stores the supported authenticators, returning false now
    // means support changed between calling supports() and authenticateRequest()
    // (which is the case with lazy firewalls)
    let authenticator = create_dummy_supports_authenticator(Some(false));
    let request = request();
    request.with_mut(|r| {
        r.attributes_mut().set(
            "_security_authenticators",
            Value::Array(PhpArray::list([value(&authenticator)])),
        );
    });

    // authenticate() is never called: it is not ported, and would fail
    let manager = create_manager(vec![value(&authenticator)]);
    assert!(manager.authenticate_request(&request).unwrap().is_none());
    assert_eq!(1, authenticator.calls.load(Ordering::SeqCst));
}
