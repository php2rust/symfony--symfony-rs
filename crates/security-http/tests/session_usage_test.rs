//! The session usage reporter (`AbstractSessionListener::onSessionUsage()`
//! with `kernel.debug`) reads the request of the session, so no code may
//! use the session while it holds the request. Not upstream's: a PHP
//! object is never locked.
//!
//! Upstream: none

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_http::authentication::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
    AuthenticationUtils, AuthenticatorInterface, DefaultAuthenticationFailureHandler,
    DefaultAuthenticationSuccessHandler,
};
use php2rs_rustfony_security_http::authenticator::{
    FormLoginAuthenticator, abstract_login_form_authenticator,
};
use php2rs_rustfony_security_http::entry_point::AuthenticationEntryPointInterface;
use php2rs_rustfony_security_http::http_utils::HttpUtils;
use rstest::{fixture, rstest};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use symfony_http_kernel::event::ExceptionEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::exception::Class;

use crate::common::{StubFailureHandler, StubSuccessHandler, kernel};
use crate::exception_listener_test::{Arguments, create_exception_listener};
use crate::form_login_authenticator_test::in_memory_provider;

/// A request whose session reads the request on each use, and the number
/// of uses.
struct Reported {
    request: RequestHandle,
    uses: Arc<AtomicUsize>,
}

fn reported(request: Request) -> Reported {
    let request = Handle::new(request);
    let uses = Arc::new(AtomicUsize::new(0));
    let reporter = {
        let request = request.downgrade();
        let uses = Arc::clone(&uses);
        Arc::new(move || {
            uses.fetch_add(1, Ordering::SeqCst);
            let request = request.upgrade().expect("the request");
            let (sender, receiver) = mpsc::channel();
            thread::spawn(move || {
                let stateless =
                    request.with(|r| r.attributes().get("_stateless", Value::Null).is_truthy());
                // The receiver is gone after the time limit.
                let _ = sender.send(stateless);
            });
            receiver
                .recv_timeout(Duration::from_secs(10))
                .expect("the request is held while the session is used");
        })
    };
    let storage = Arc::new(MockArraySessionStorage::new("MOCKSESSID", None));
    let session = Session::new(storage, None, None, Some(reporter)).unwrap();
    request.with_mut(|r| r.set_session(Arc::new(session)));
    Reported { request, uses }
}

#[fixture]
fn get() -> Reported {
    reported(Request::create("/").unwrap())
}

#[fixture]
fn login() -> Reported {
    let login = Create {
        method: Some("POST".into()),
        parameters: php_array!["_username" => "test", "_password" => "s$cr$t"],
        ..Create::default()
    };
    reported(Request::create_with("/login_check", login).unwrap())
}

fn assert_used(reported: &Reported) {
    assert_ne!(0, reported.uses.load(Ordering::SeqCst));
}

fn authentication_error() -> Error {
    Error::new(Class::Authentication, "")
}

struct EntryPoint;

impl AuthenticationEntryPointInterface for EntryPoint {
    fn start(&self, _: &RequestHandle, _: Option<&Error>) -> Result<Response, Throwable> {
        Ok(Response::default())
    }
}

#[rstest]
fn exception_listener_saves_the_target_path(get: Reported) {
    let mut event = ExceptionEvent::new(
        kernel(),
        get.request.clone(),
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        Arc::new(authentication_error()),
        false,
        None,
    );
    let listener = create_exception_listener(Arguments {
        authentication_entry_point: Some(Arc::new(EntryPoint)),
        ..Arguments::default()
    });

    listener.on_kernel_exception(&mut event).unwrap();

    assert!(event.get_response().is_some());
    assert_used(&get);
}

#[rstest]
fn authentication_utils_read_the_session(get: Reported) {
    // a session without a cookie and without an id is new and is not read
    get.request
        .with_mut(|r| r.cookies_mut().set("MOCKSESSID", Value::from("1")))
        .unwrap();
    let request_stack = RequestStack::default();
    request_stack.push(get.request.clone());
    let utils = AuthenticationUtils::new(request_stack);

    assert!(utils.get_last_authentication_error(true).unwrap().is_none());
    assert_used(&get);
    get.uses.store(0, Ordering::SeqCst);
    assert_eq!(Value::from(""), utils.get_last_username().unwrap());
    assert_used(&get);
}

#[rstest]
fn failure_handler_saves_the_error(login: Reported) {
    DefaultAuthenticationFailureHandler::new(
        kernel(),
        Arc::new(HttpUtils::default()),
        &PhpArray::new(),
        None,
        None,
    )
    .on_authentication_failure(&login.request, &authentication_error())
    .unwrap();

    assert_used(&login);
}

#[rstest]
fn success_handler_reads_the_target_path(login: Reported) {
    let handler = DefaultAuthenticationSuccessHandler::new(
        Arc::new(HttpUtils::default()),
        &PhpArray::new(),
        None,
    );
    handler.set_firewall_name("main");

    handler
        .on_authentication_success(&login.request, &NullToken::new_ref())
        .unwrap();

    assert_used(&login);
}

#[rstest]
fn form_login_saves_the_username(login: Reported) {
    FormLoginAuthenticator::new(
        Arc::new(HttpUtils::default()),
        Arc::new(in_memory_provider()),
        Arc::new(StubSuccessHandler),
        Arc::new(StubFailureHandler),
        &PhpArray::new(),
    )
    .authenticate(&login.request)
    .unwrap();

    assert_used(&login);
}

#[rstest]
fn login_form_authenticator_saves_the_error(login: Reported) {
    abstract_login_form_authenticator::on_authentication_failure(
        &login.request,
        &authentication_error(),
        "/login".into(),
    )
    .unwrap();

    assert_used(&login);
}
