//! Port of `Tests/Firewall/ExceptionListenerTest.php`.
//!
//! `createMock(HttpUtils::class)` of the error page test is a real
//! `HttpUtils`: its `createRequest()` gives the same `/error` request.
//! `assertSame()` of a previous exception is `Arc::ptr_eq`.
//!
//! Upstream: symfony/security-http Tests/Firewall/ExceptionListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::{Handle, PhpString, Value};
use rstest::rstest;
use symfony_event_dispatcher::{EventDispatcher, ListenerIntrospectionInterface};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ExceptionEvent;
use symfony_http_kernel::exception::{HttpException, PhpClass, PhpException, Throwable, same};
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents, KernelRef};
use symfony_security_core::Error;
use symfony_security_core::authentication::authentication_trust_resolver::AuthenticationTrustResolverInterface;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{NullToken, TokenInterface, TokenRef};
use symfony_security_core::exception::Class;
use symfony_security_http::authorization::AccessDeniedHandlerInterface;
use symfony_security_http::entry_point::AuthenticationEntryPointInterface;
use symfony_security_http::firewall::{ExceptionListener, ExceptionListenerOptions};
use symfony_security_http::firewall_map::RegisteredListener;
use symfony_security_http::http_utils::HttpUtils;

use crate::common::{kernel, mock_session};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

fn response(content: &str, status: i64) -> Response {
    Response::new(
        Some(content),
        status,
        ResponseHeaderBag::new(Vec::<(&str, &str)>::new()).unwrap(),
    )
    .unwrap()
}

fn content(response: &ResponseHandle) -> String {
    response.with(|r| r.get_content().unwrap().to_string_lossy().into_owned())
}

fn status(response: &ResponseHandle) -> i64 {
    response.with(Response::get_status_code)
}

/// `createMock(AuthenticationEntryPointInterface::class)` expecting one
/// `start()` call.
struct EntryPoint {
    response: Mutex<Option<Response>>,
    calls: AtomicUsize,
}

impl AuthenticationEntryPointInterface for EntryPoint {
    fn start(&self, _: &RequestHandle, _: Option<&Error>) -> Result<Response, Throwable> {
        assert_eq!(0, self.calls.fetch_add(1, Ordering::SeqCst));
        Ok(self.response.lock().unwrap().take().unwrap())
    }
}

fn create_entry_point(response: Option<Response>) -> Arc<EntryPoint> {
    Arc::new(EntryPoint {
        response: Mutex::new(Some(response.unwrap_or_else(|| self::response("OK", 200)))),
        calls: AtomicUsize::new(0),
    })
}

/// `createMock(AuthenticationTrustResolverInterface::class)` expecting
/// one `isFullFledged()` call.
struct TrustResolver {
    full_fledged: bool,
    calls: AtomicUsize,
}

impl AuthenticationTrustResolverInterface for TrustResolver {
    fn is_authenticated(&self, _: Option<&dyn TokenInterface>) -> bool {
        false
    }

    fn is_remember_me(&self, _: Option<&dyn TokenInterface>) -> bool {
        false
    }

    fn is_full_fledged(&self, _: Option<&dyn TokenInterface>) -> bool {
        assert_eq!(0, self.calls.fetch_add(1, Ordering::SeqCst));
        self.full_fledged
    }
}

fn create_trust_resolver(full_fledged: bool) -> Arc<TrustResolver> {
    Arc::new(TrustResolver {
        full_fledged,
        calls: AtomicUsize::new(0),
    })
}

/// `createStub(AuthenticationTrustResolverInterface::class)`: `false`
/// everywhere.
struct StubTrustResolver;

impl AuthenticationTrustResolverInterface for StubTrustResolver {
    fn is_authenticated(&self, _: Option<&dyn TokenInterface>) -> bool {
        false
    }

    fn is_remember_me(&self, _: Option<&dyn TokenInterface>) -> bool {
        false
    }

    fn is_full_fledged(&self, _: Option<&dyn TokenInterface>) -> bool {
        false
    }
}

fn create_event(exception: &Throwable, kernel: KernelRef) -> ExceptionEvent {
    let request = Handle::new(Request::create("/").unwrap());
    ExceptionEvent::new(
        kernel,
        request,
        MAIN_REQUEST,
        Arc::clone(exception),
        false,
        None,
    )
}

#[derive(Default)]
pub(crate) struct Arguments {
    pub(crate) token_storage: Option<Arc<dyn TokenStorageInterface>>,
    pub(crate) trust_resolver: Option<Arc<dyn AuthenticationTrustResolverInterface>>,
    pub(crate) http_utils: Option<Arc<HttpUtils>>,
    pub(crate) authentication_entry_point: Option<Arc<dyn AuthenticationEntryPointInterface>>,
    pub(crate) error_page: Option<String>,
    pub(crate) access_denied_handler: Option<Arc<dyn AccessDeniedHandlerInterface>>,
}

pub(crate) fn create_exception_listener(arguments: Arguments) -> Arc<ExceptionListener> {
    ExceptionListener::new(
        arguments
            .token_storage
            .unwrap_or_else(|| Arc::new(TokenStorage::new())),
        arguments
            .trust_resolver
            .unwrap_or_else(|| Arc::new(StubTrustResolver)),
        arguments
            .http_utils
            .unwrap_or_else(|| Arc::new(HttpUtils::default())),
        "key",
        ExceptionListenerOptions {
            authentication_entry_point: arguments.authentication_entry_point,
            error_page: arguments.error_page,
            access_denied_handler: arguments.access_denied_handler,
            ..ExceptionListenerOptions::default()
        },
    )
}

fn shared(error: Error) -> Throwable {
    Arc::new(error)
}

fn logic_exception(previous: &Throwable) -> Throwable {
    PhpException::new(PhpClass::LogicException, "random")
        .with_previous(Arc::clone(previous))
        .throwable()
}

fn authentication_exception(message: &str) -> Error {
    Error::new(Class::Authentication, message)
}

fn access_denied_exception(message: &str) -> Error {
    Error::access_denied(message)
}

/// `getAuthenticationExceptionProvider()`: the exception, the expected
/// `HttpException`'s previous exception and message.
fn get_authentication_exception_provider(case: usize) -> (Throwable, Throwable, &'static str) {
    match case {
        0 => {
            let e = shared(authentication_exception(""));
            (Arc::clone(&e), e, "")
        }
        1 => {
            let e = shared(authentication_exception(""));
            (logic_exception(&e), e, "")
        }
        2 => {
            let e = shared(
                authentication_exception("embed").with_previous(authentication_exception("")),
            );
            (logic_exception(&e), e, "embed")
        }
        3 => {
            let e = shared(
                authentication_exception("embed")
                    .with_previous(access_denied_exception("Access Denied.")),
            );
            (logic_exception(&e), e, "embed")
        }
        _ => {
            let e = shared(
                authentication_exception("random")
                    .with_previous(Error::php("\\LogicException", "")),
            );
            (Arc::clone(&e), e, "random")
        }
    }
}

#[rstest]
fn testAuthenticationExceptionWithoutEntryPoint(#[values(0, 1, 2, 3, 4)] case: usize) {
    let (exception, previous, message) = get_authentication_exception_provider(case);
    let mut event = create_event(&exception, kernel());

    let listener = create_exception_listener(Arguments::default());
    listener.on_kernel_exception(&mut event).unwrap();

    assert!(event.get_response().is_none());
    let thrown = event.get_throwable();
    let http = thrown
        .downcast_ref::<HttpException>()
        .expect("an HttpException");
    assert_eq!(401, http.get_status_code());
    assert_eq!(PhpString::from(message), *http.get_message());
    assert_eq!(0, http.get_code());
    assert!(same(http.get_previous().unwrap(), &previous));
}

#[rstest]
fn testAuthenticationExceptionWithEntryPoint(#[values(0, 1, 2, 3, 4)] case: usize) {
    let (exception, _, _) = get_authentication_exception_provider(case);
    let mut event = create_event(&exception, kernel());

    let entry_point = create_entry_point(Some(response("Forbidden", 403)));
    let listener = create_exception_listener(Arguments {
        authentication_entry_point: Some(entry_point.clone()),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert!(event.is_allowing_custom_response_code());

    let response = event.get_response().unwrap();
    assert_eq!("Forbidden", content(response));
    assert_eq!(403, status(response));
    assert!(same(event.get_throwable(), &exception));
    assert_eq!(1, entry_point.calls.load(Ordering::SeqCst));
}

/// `getAccessDeniedExceptionProvider()`: the exception, and the expected
/// previous exception of the event's throwable.
fn get_access_denied_exception_provider(case: usize) -> (Throwable, Throwable) {
    match case {
        0 => {
            let e = shared(access_denied_exception("Access Denied."));
            (Arc::clone(&e), e)
        }
        1 => {
            let e = shared(access_denied_exception("Access Denied."));
            (logic_exception(&e), e)
        }
        2 => {
            let e = shared(
                access_denied_exception("embed")
                    .with_previous(access_denied_exception("Access Denied.")),
            );
            (logic_exception(&e), e)
        }
        3 => {
            let e = shared(
                access_denied_exception("embed").with_previous(authentication_exception("")),
            );
            (logic_exception(&e), e)
        }
        _ => {
            let e = shared(
                access_denied_exception("random").with_previous(Error::php("\\LogicException", "")),
            );
            (Arc::clone(&e), e)
        }
    }
}

fn assert_previous(event: &ExceptionEvent, expected: &Throwable) {
    let http = event
        .get_throwable()
        .downcast_ref::<HttpException>()
        .expect("an AccessDeniedHttpException");
    assert!(same(http.get_previous().unwrap(), expected));
}

#[rstest]
fn testAccessDeniedExceptionFullFledgedAndWithoutAccessDeniedHandlerAndWithoutErrorPage(
    #[values(0, 1, 2, 3, 4)] case: usize,
) {
    let (exception, event_exception) = get_access_denied_exception_provider(case);
    let mut event = create_event(&exception, kernel());

    let trust_resolver = create_trust_resolver(true);
    let listener = create_exception_listener(Arguments {
        trust_resolver: Some(trust_resolver.clone()),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert!(event.get_response().is_none());
    assert_previous(&event, &event_exception);
    assert_eq!(1, trust_resolver.calls.load(Ordering::SeqCst));
}

/// `createStub(HttpKernelInterface::class)` whose `handle()` returns
/// `new Response('Unauthorized', 401)`.
struct UnauthorizedKernel;

impl HttpKernelInterface for UnauthorizedKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(response("Unauthorized", 401)))
    }
}

#[rstest]
fn testAccessDeniedExceptionFullFledgedAndWithoutAccessDeniedHandlerAndWithErrorPage(
    #[values(0, 1, 2, 3, 4)] case: usize,
) {
    let (exception, event_exception) = get_access_denied_exception_provider(case);
    let mut event = create_event(&exception, Arc::new(UnauthorizedKernel));

    let listener = create_exception_listener(Arguments {
        trust_resolver: Some(create_trust_resolver(true)),
        error_page: Some("/error".to_owned()),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert!(event.is_allowing_custom_response_code());

    let response = event.get_response().unwrap();
    assert_eq!("Unauthorized", content(response));
    assert_eq!(401, status(response));
    assert_previous(&event, &event_exception);
}

/// `createMock(AccessDeniedHandlerInterface::class)` expecting one
/// `handle()` call that returns `new Response('error')`.
#[derive(Default)]
struct AccessDeniedHandler {
    calls: AtomicUsize,
}

impl AccessDeniedHandlerInterface for AccessDeniedHandler {
    fn handle(&self, _: &RequestHandle, _: &Error) -> Result<Option<Response>, Throwable> {
        assert_eq!(0, self.calls.fetch_add(1, Ordering::SeqCst));
        Ok(Some(response("error", 200)))
    }
}

#[rstest]
fn testAccessDeniedExceptionFullFledgedAndWithAccessDeniedHandlerAndWithoutErrorPage(
    #[values(0, 1, 2, 3, 4)] case: usize,
) {
    let (exception, event_exception) = get_access_denied_exception_provider(case);
    let mut event = create_event(&exception, kernel());

    let access_denied_handler = Arc::new(AccessDeniedHandler::default());
    let listener = create_exception_listener(Arguments {
        trust_resolver: Some(create_trust_resolver(true)),
        access_denied_handler: Some(access_denied_handler.clone()),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert_eq!("error", content(event.get_response().unwrap()));
    assert_previous(&event, &event_exception);
    assert_eq!(1, access_denied_handler.calls.load(Ordering::SeqCst));
}

/// `createMock(TokenStorageInterface::class)` expecting one `getToken()`
/// call that returns a `NullToken`.
#[derive(Default)]
struct NullTokenStorage {
    calls: AtomicUsize,
}

impl TokenStorageInterface for NullTokenStorage {
    fn get_token(&self) -> Result<Option<TokenRef>, Error> {
        assert_eq!(0, self.calls.fetch_add(1, Ordering::SeqCst));
        Ok(Some(NullToken::new_ref()))
    }

    fn set_token(&self, _: Option<TokenRef>) -> Result<(), Error> {
        Ok(())
    }
}

#[rstest]
fn testAccessDeniedExceptionNotFullFledged(#[values(0, 1, 2, 3, 4)] case: usize) {
    let (exception, event_exception) = get_access_denied_exception_provider(case);
    let mut event = create_event(&exception, kernel());

    let token_storage = Arc::new(NullTokenStorage::default());
    let entry_point = create_entry_point(None);
    let listener = create_exception_listener(Arguments {
        token_storage: Some(token_storage.clone()),
        trust_resolver: Some(create_trust_resolver(false)),
        authentication_entry_point: Some(entry_point.clone()),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert_eq!("OK", content(event.get_response().unwrap()));
    assert_previous(&event, &event_exception);
    assert_eq!(1, token_storage.calls.load(Ordering::SeqCst));
    assert_eq!(1, entry_point.calls.load(Ordering::SeqCst));
}

#[test]
fn testLogoutException() {
    let exception = shared(Error::new(Class::Logout, "Invalid CSRF."));
    let mut event = create_event(&exception, kernel());

    let listener = create_exception_listener(Arguments::default());
    listener.on_kernel_exception(&mut event).unwrap();

    let http = event
        .get_throwable()
        .downcast_ref::<HttpException>()
        .expect("an AccessDeniedHttpException");
    assert_eq!("Invalid CSRF.", http.get_message().to_string_lossy());
    assert_eq!(403, http.get_status_code());
}

#[test]
fn testUnregister() {
    let listener = create_exception_listener(Arguments::default());
    let dispatcher = EventDispatcher::new();

    listener.register(&dispatcher).unwrap();
    assert!(dispatcher.has_listeners(None));
    assert_eq!(1, dispatcher.get_listeners(KernelEvents::EXCEPTION).len());

    listener.unregister(&dispatcher).unwrap();
    assert!(!dispatcher.has_listeners(None));
}

#[rstest]
#[case::no_fetch_metadata(&[], Some("http://localhost/protected"))]
#[case::navigation(&[("Sec-Fetch-Mode", "navigate")], Some("http://localhost/protected"))]
#[case::fetch_as_used_by_turbo(&[("Sec-Fetch-Mode", "cors")], Some("http://localhost/protected"))]
#[case::image(&[("Sec-Fetch-Mode", "no-cors"), ("Sec-Fetch-Dest", "image")], None)]
#[case::script(&[("Sec-Fetch-Mode", "no-cors"), ("Sec-Fetch-Dest", "script")], None)]
#[case::xml_http_request(&[("X-Requested-With", "XMLHttpRequest")], None)]
fn testTargetPathIsNotSavedForSubresources(
    #[case] headers: &[(&str, &str)],
    #[case] target_path: Option<&str>,
) {
    let mut request = Request::create("/protected").unwrap();
    for (name, value) in headers {
        request
            .headers_mut()
            .set(name.as_bytes(), *value, true)
            .unwrap();
    }
    let session = mock_session();
    request.set_session(session.clone());
    let mut event = ExceptionEvent::new(
        kernel(),
        Handle::new(request),
        MAIN_REQUEST,
        shared(authentication_exception("")),
        false,
        None,
    );

    let listener = create_exception_listener(Arguments {
        authentication_entry_point: Some(create_entry_point(None)),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert_eq!(
        target_path.map_or(Value::Null, Value::from),
        session
            .get("_security.key.target_path", Value::Null)
            .unwrap()
    );
}
