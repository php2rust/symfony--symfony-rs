//! Port of `Tests/Firewall/LogoutListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/Firewall/LogoutListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_security_http::event::LogoutEvent;
use php2rs_rustfony_security_http::firewall::{
    FirewallListenerInterface, LogoutListener, LogoutOptions,
};
use php2rs_rustfony_security_http::http_utils::HttpUtils;
use rstest::{fixture, rstest};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::exception::Class;
use symfony_security_csrf::CsrfTokenManagerRef;

use crate::common::{MockCsrfTokenManager, kernel, request, security_error};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

/// `setUp()`.
struct Setup {
    token_storage: Arc<TokenStorage>,
    event_dispatcher: Arc<EventDispatcher>,
}

#[fixture]
fn setup() -> Setup {
    let token_storage = Arc::new(TokenStorage::new());
    token_storage.set_token(Some(NullToken::new_ref())).unwrap();
    Setup {
        token_storage,
        event_dispatcher: Arc::new(EventDispatcher::new()),
    }
}

impl Setup {
    /// `getListener()`.
    fn listener(&self, csrf_token_manager: Option<CsrfTokenManagerRef>) -> LogoutListener {
        LogoutListener::new(
            self.token_storage.clone(),
            Arc::new(HttpUtils::new(None, None, None, None)),
            self.event_dispatcher.clone(),
            LogoutOptions {
                csrf_parameter: "_csrf_token".to_owned(),
                csrf_token_id: "logout".to_owned(),
                logout_path: Some("/logout".to_owned()),
            },
            Some(csrf_token_manager.unwrap_or_else(|| MockCsrfTokenManager::returning(false))),
        )
    }

    /// A `LogoutEvent` listener that sets the response.
    fn set_response_on_logout(&self, response: &ResponseHandle) {
        let response = response.clone();
        self.event_dispatcher
            .add_listener(
                LogoutEvent::CLASS,
                Listener::closure(move |event, _, _| {
                    event
                        .downcast_mut::<LogoutEvent>()
                        .unwrap()
                        .set_response(response.clone());
                    Ok(())
                }),
                0,
            )
            .unwrap();
    }

    fn token_is_null(&self) -> bool {
        self.token_storage.get_token().unwrap().is_none()
    }
}

fn create(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

fn event(request: RequestHandle) -> RequestEvent {
    RequestEvent::new(kernel(), request, Some(MAIN_REQUEST))
}

#[rstest]
fn testHandleUnmatchedPath(setup: Setup) {
    let listener = setup.listener(None);

    assert_eq!(Some(false), listener.supports(&request()).unwrap());
}

#[rstest]
fn testHandleMatchedPathWithCsrfValidation(setup: Setup) {
    let csrf_token_manager = MockCsrfTokenManager::returning(true);
    let listener = setup.listener(Some(csrf_token_manager.clone()));
    let request = create("/logout?_csrf_token=token");

    let response = Handle::new(Response::default());
    setup.set_response_on_logout(&response);

    let mut event = event(request.clone());

    assert_eq!(Some(true), listener.supports(&request).unwrap());
    listener.authenticate(&mut event).unwrap();

    assert_eq!(1, csrf_token_manager.checked.lock().unwrap().len());
    assert!(event.get_response().unwrap().same(&response));
    assert!(setup.token_is_null());
}

#[rstest]
fn testHandleMatchedPathWithCsrfInQueryParamAndBody(setup: Setup) {
    let csrf_token_manager = MockCsrfTokenManager::returning(true);
    let listener = setup.listener(Some(csrf_token_manager.clone()));
    let request = Handle::new(
        Request::create_with(
            "/logout?_csrf_token=token",
            Create {
                method: Some("GET".into()),
                parameters: PhpArray::from_iter([("_csrf_token", Value::from("token2"))]),
                ..Create::default()
            },
        )
        .unwrap(),
    );

    let response = Handle::new(Response::default());
    setup.set_response_on_logout(&response);

    let mut event = event(request.clone());

    assert_eq!(Some(true), listener.supports(&request).unwrap());
    listener.authenticate(&mut event).unwrap();

    let checked = csrf_token_manager.checked.lock().unwrap().clone();
    assert_eq!(1, checked.len());
    assert_eq!("token2", checked[0].get_value());
    assert!(event.get_response().unwrap().same(&response));
    assert!(setup.token_is_null());
}

#[rstest]
fn testHandleMatchedPathWithoutCsrfValidation(setup: Setup) {
    let listener = LogoutListener::new(
        setup.token_storage.clone(),
        Arc::new(HttpUtils::new(None, None, None, None)),
        setup.event_dispatcher.clone(),
        LogoutOptions::default(),
        None,
    );

    let request = create("/logout");

    let response = Handle::new(Response::default());
    setup.set_response_on_logout(&response);

    let mut event = event(request.clone());

    assert_eq!(Some(true), listener.supports(&request).unwrap());
    listener.authenticate(&mut event).unwrap();

    assert!(event.get_response().unwrap().same(&response));
    assert!(setup.token_is_null());
}

#[rstest]
fn testNoResponseSet(setup: Setup) {
    let listener = LogoutListener::new(
        setup.token_storage.clone(),
        Arc::new(HttpUtils::new(None, None, None, None)),
        setup.event_dispatcher,
        LogoutOptions::default(),
        None,
    );
    let request = create("/logout");
    let mut event = event(request.clone());

    assert_eq!(Some(true), listener.supports(&request).unwrap());
    listener.authenticate(&mut event).unwrap();

    assert!(event.get_response().is_none());
}

#[rstest]
#[case::invalid(Some(Value::from("invalid")))]
#[case::array(Some(Value::Array(PhpArray::from_iter([("in", Value::from("valid"))]))))]
#[case::null(None)]
fn testCsrfValidationFails(setup: Setup, #[case] invalid_token: Option<Value>) {
    let listener = setup.listener(Some(MockCsrfTokenManager::returning(false)));
    let request = create("/logout");
    if let Some(invalid_token) = invalid_token {
        request.with_mut(|r| r.query_mut().set("_csrf_token", invalid_token).unwrap());
    }

    assert_eq!(Some(true), listener.supports(&request).unwrap());
    let error = listener.authenticate(&mut event(request)).unwrap_err();

    assert!(matches!(security_error(&error).class, Class::Logout));
}
