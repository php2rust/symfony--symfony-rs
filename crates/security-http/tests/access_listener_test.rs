//! Port of `Tests/Firewall/AccessListenerTest.php`.
//!
//! The anonymous `AbstractToken` subclass of the first test is a
//! `UsernamePasswordToken` here: the listener only passes it on.
//! `authenticate(new LazyResponseEvent($event))` is
//! [`LazyResponseEvent::run`] with the one listener.
//!
//! Upstream: symfony/security-http Tests/Firewall/AccessListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_map::{AccessMap, AccessMapInterface, Patterns};
use php2rs_rustfony_security_http::event::LazyResponseEvent;
use php2rs_rustfony_security_http::firewall::{AccessListener, FirewallListenerInterface};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::{Throwable, message_of};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::token_interface::is_instance_of;
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::authorization::AccessDecision;
use symfony_security_core::authorization::access_decision_manager::{
    AccessDecisionManagerInterface, MultipleAttributes,
};
use symfony_security_core::authorization::voter::authenticated_voter::PUBLIC_ACCESS;
use symfony_security_core::exception::Class;
use symfony_security_core::user::InMemoryUser;

use crate::common::{kernel, request, security_error};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
const NULL_TOKEN: &str = "Symfony\\Component\\Security\\Core\\Authentication\\Token\\NullToken";

/// `createMock(AccessMapInterface::class)` expecting one
/// `getPatterns($request)` call.
struct MockAccessMap {
    request: RequestHandle,
    patterns: Patterns,
    calls: AtomicUsize,
}

impl MockAccessMap {
    fn new(request: &RequestHandle, attributes: Option<PhpArray>) -> Arc<Self> {
        Arc::new(Self {
            request: request.clone(),
            patterns: (attributes, None),
            calls: AtomicUsize::new(0),
        })
    }

    fn assert_called_once(&self) {
        assert_eq!(1, self.calls.load(Ordering::SeqCst));
    }
}

impl AccessMapInterface for MockAccessMap {
    fn get_patterns(&self, request: &RequestHandle) -> Result<Patterns, Throwable> {
        assert!(request.same(&self.request));
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.patterns.clone())
    }
}

/// A `decide()` call: token, attributes, object, the multiple attributes
/// argument.
type Decision = (TokenRef, Vec<Value>, Value, MultipleAttributes);

/// `createMock(AccessDecisionManagerInterface::class)`.
struct MockAccessDecisionManager {
    granted: bool,
    calls: Mutex<Vec<Decision>>,
}

impl MockAccessDecisionManager {
    fn returning(granted: bool) -> Arc<Self> {
        Arc::new(Self {
            granted,
            calls: Mutex::default(),
        })
    }

    fn the_call(&self) -> Decision {
        let calls = self.calls.lock().unwrap();
        assert_eq!(1, calls.len());
        calls[0].clone()
    }
}

impl AccessDecisionManagerInterface for MockAccessDecisionManager {
    fn decide(
        &self,
        token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.decide_allowing(
            token,
            attributes,
            object,
            access_decision,
            MultipleAttributes::Refuse,
        )
    }

    fn decide_allowing(
        &self,
        token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        _access_decision: Option<&mut AccessDecision>,
        allow_multiple_attributes: MultipleAttributes,
    ) -> Result<bool, Error> {
        self.calls.lock().unwrap().push((
            token.clone(),
            attributes.to_vec(),
            object.clone(),
            allow_multiple_attributes,
        ));
        Ok(self.granted)
    }
}

/// `createMock(TokenStorageInterface::class)` expecting no call.
struct UntouchedTokenStorage;

impl TokenStorageInterface for UntouchedTokenStorage {
    fn get_token(&self) -> Result<Option<TokenRef>, Error> {
        panic!("getToken() must not be called");
    }

    fn set_token(&self, _: Option<TokenRef>) -> Result<(), Error> {
        panic!("setToken() must not be called");
    }
}

fn event(request: &RequestHandle) -> RequestEvent {
    RequestEvent::new(kernel(), request.clone(), Some(MAIN_REQUEST))
}

fn token(name: &str, password: Option<&str>, firewall: &str) -> TokenRef {
    let user = InMemoryUser::new(Some(name), password, vec!["ROLE_USER".to_owned()], true)
        .unwrap()
        .into_ref();
    UsernamePasswordToken::new(user, firewall, vec!["ROLE_USER".to_owned()])
        .unwrap()
        .into_ref()
}

fn storage_with(token: &TokenRef) -> Arc<TokenStorage> {
    let storage = Arc::new(TokenStorage::new());
    storage.set_token(Some(token.clone())).unwrap();
    storage
}

fn public_access() -> PhpArray {
    PhpArray::list([Value::from(PUBLIC_ACCESS)])
}

fn assert_access_denied(e: &Throwable) {
    assert!(matches!(security_error(e).class, Class::AccessDenied(_)));
}

#[test]
fn testHandleWhenTheAccessDecisionManagerDecidesToRefuseAccess() {
    let request = request();
    let access_map = MockAccessMap::new(&request, Some(php_array!["foo" => "bar"]));
    let token = token("wouter", None, "main");
    let token_storage = storage_with(&token);
    let access_decision_manager = MockAccessDecisionManager::returning(false);

    let listener = AccessListener::new(
        token_storage,
        access_decision_manager.clone(),
        access_map.clone(),
        false,
    )
    .unwrap();

    assert_eq!(Some(true), listener.supports(&request).unwrap());
    let e = listener.authenticate(&mut event(&request)).unwrap_err();
    assert_access_denied(&e);

    access_map.assert_called_once();
    let (decided_token, attributes, object, _) = access_decision_manager.the_call();
    assert!(Arc::ptr_eq(&decided_token, &token));
    assert_eq!(vec![Value::from("bar")], attributes);
    assert!(RequestObject::handle(&object).unwrap().same(&request));
}

#[test]
fn testHandleWhenThereIsNoAccessMapEntryMatchingTheRequest() {
    let request = request();
    let access_map = MockAccessMap::new(&request, None);

    let listener = AccessListener::new(
        Arc::new(UntouchedTokenStorage),
        MockAccessDecisionManager::returning(false),
        access_map.clone(),
        false,
    )
    .unwrap();

    assert_eq!(None, listener.supports(&request).unwrap());
    listener.authenticate(&mut event(&request)).unwrap();
    access_map.assert_called_once();
}

#[test]
fn testHandleWhenAccessMapReturnsEmptyAttributes() {
    let request = request();
    let access_map = MockAccessMap::new(&request, Some(PhpArray::new()));

    let listener: Arc<dyn FirewallListenerInterface> = Arc::new(
        AccessListener::new(
            Arc::new(UntouchedTokenStorage),
            MockAccessDecisionManager::returning(false),
            access_map.clone(),
            false,
        )
        .unwrap(),
    );

    let event = event(&request);

    assert_eq!(None, listener.supports(&request).unwrap());
    LazyResponseEvent::run(&event, &[listener]).unwrap();
    access_map.assert_called_once();
}

#[test]
fn testHandleWhenTheSecurityTokenStorageHasNoToken() {
    let token_storage = Arc::new(TokenStorage::new());
    let request = request();
    let access_map = MockAccessMap::new(&request, Some(php_array!["foo" => "bar"]));
    let access_decision_manager = MockAccessDecisionManager::returning(false);

    let listener = AccessListener::new(
        token_storage,
        access_decision_manager.clone(),
        access_map.clone(),
        false,
    )
    .unwrap();

    assert_eq!(Some(true), listener.supports(&request).unwrap());
    let e = listener.authenticate(&mut event(&request)).unwrap_err();
    assert_access_denied(&e);

    access_map.assert_called_once();
    let (decided_token, _, _, _) = access_decision_manager.the_call();
    assert!(is_instance_of(&*decided_token, NULL_TOKEN));
}

#[test]
fn testHandleWhenPublicAccessIsAllowed() {
    let token_storage = Arc::new(TokenStorage::new());
    let request = request();
    let access_map = MockAccessMap::new(&request, Some(public_access()));
    let access_decision_manager = MockAccessDecisionManager::returning(true);

    let listener = AccessListener::new(
        token_storage,
        access_decision_manager.clone(),
        access_map.clone(),
        false,
    )
    .unwrap();

    assert_eq!(None, listener.supports(&request).unwrap());
    listener.authenticate(&mut event(&request)).unwrap();

    access_map.assert_called_once();
    let (decided_token, attributes, _, _) = access_decision_manager.the_call();
    assert!(is_instance_of(&*decided_token, NULL_TOKEN));
    assert_eq!(vec![Value::from(PUBLIC_ACCESS)], attributes);
}

#[test]
fn testHandleWhenPublicAccessWhileAuthenticated() {
    let token = token("Wouter", None, "main");
    let token_storage = storage_with(&token);
    let request = request();
    let access_map = MockAccessMap::new(&request, Some(public_access()));
    let access_decision_manager = MockAccessDecisionManager::returning(true);

    let listener = AccessListener::new(
        token_storage,
        access_decision_manager.clone(),
        access_map.clone(),
        false,
    )
    .unwrap();

    assert_eq!(None, listener.supports(&request).unwrap());
    listener.authenticate(&mut event(&request)).unwrap();

    access_map.assert_called_once();
    let (decided_token, attributes, _, _) = access_decision_manager.the_call();
    assert!(Arc::ptr_eq(&decided_token, &token));
    assert_eq!(vec![Value::from(PUBLIC_ACCESS)], attributes);
}

#[test]
fn testHandleWithMultipleAttributesShouldBeHandledAsAnd() {
    let request = request();
    let access_map = MockAccessMap::new(&request, Some(php_array!["foo" => "bar", "bar" => "baz"]));
    let authenticated_token = token("test", Some("test"), "test");
    let token_storage = storage_with(&authenticated_token);
    let access_decision_manager = MockAccessDecisionManager::returning(true);

    let listener = AccessListener::new(
        token_storage,
        access_decision_manager.clone(),
        access_map.clone(),
        false,
    )
    .unwrap();

    assert_eq!(Some(true), listener.supports(&request).unwrap());
    listener.authenticate(&mut event(&request)).unwrap();

    access_map.assert_called_once();
    let (decided_token, attributes, object, allow) = access_decision_manager.the_call();
    assert!(Arc::ptr_eq(&decided_token, &authenticated_token));
    assert_eq!(vec![Value::from("bar"), Value::from("baz")], attributes);
    assert!(RequestObject::handle(&object).unwrap().same(&request));
    assert_eq!(MultipleAttributes::Allow, allow);
}

#[test]
fn testLazyPublicPagesShouldNotAccessTokenStorage() {
    let request = request();
    let access_map = MockAccessMap::new(&request, Some(public_access()));

    let listener: Arc<dyn FirewallListenerInterface> = Arc::new(
        AccessListener::new(
            Arc::new(UntouchedTokenStorage),
            MockAccessDecisionManager::returning(false),
            access_map.clone(),
            false,
        )
        .unwrap(),
    );

    assert_eq!(None, listener.supports(&request).unwrap());
    LazyResponseEvent::run(&event(&request), &[listener]).unwrap();
    access_map.assert_called_once();
}

#[test]
fn testConstructWithTrueExceptionOnNoToken() {
    let Err(e) = AccessListener::new(
        Arc::new(UntouchedTokenStorage),
        MockAccessDecisionManager::returning(false),
        Arc::new(AccessMap::new()),
        true,
    ) else {
        panic!("a LogicException");
    };

    assert_eq!(
        "Argument $exceptionOnNoToken of \"Symfony\\Component\\Security\\Http\\Firewall\\AccessListener::__construct()\" must be set to \"false\".",
        message_of(&*e).to_string_lossy()
    );
}
