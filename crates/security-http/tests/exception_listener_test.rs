//! Port of `Tests/Firewall/ExceptionListenerTest.php`.
//!
//! `createMock(HttpUtils::class)` of the error page test is a real
//! `HttpUtils`: its `createRequest()` gives the same `/error` request.
//! `assertSame()` of a previous exception is `Arc::ptr_eq`.
//!
//! Upstream: symfony/security-http Tests/Firewall/ExceptionListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use php2rs_compatibility_tools::value::value::new_object;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, PhpString, Thrown, Value};
use php2rs_rustfony_security_http::attribute::IsGrantedContext;
use php2rs_rustfony_security_http::authorization::AccessDeniedHandlerInterface;
use php2rs_rustfony_security_http::entry_point::{
    AuthenticationEntryPointInterface, ReAuthenticationEntryPointInterface,
    RedirectAuthenticationEntryPoint,
};
use php2rs_rustfony_security_http::firewall::{ExceptionListener, ExceptionListenerOptions};
use php2rs_rustfony_security_http::http_utils::HttpUtils;
use php2rs_rustfony_security_http::security_request_attributes::SecurityRequestAttributes;
use psr_log::{ContextValue, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_event_dispatcher::{
    Closure, EventDispatcher, EventDispatcherInterface, Listener, ListenerIntrospectionInterface,
};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ExceptionEvent;
use symfony_http_kernel::exception::{HttpException, PhpClass, PhpException, Throwable, same};
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents, KernelRef};
use symfony_security_core::Error;
use symfony_security_core::authentication::AuthenticationTrustResolver;
use symfony_security_core::authentication::authentication_trust_resolver::AuthenticationTrustResolverInterface;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::authentication::token::{
    NullToken, RememberMeToken, TokenInterface, TokenRef, UsernamePasswordToken,
};
use symfony_security_core::authorization::access_decision_manager::{MultipleAttributes, Voters};
use symfony_security_core::authorization::authorization_checker::AuthorizationCheckerObject;
use symfony_security_core::authorization::expression_language::expression_language;
use symfony_security_core::authorization::voter::authenticated_voter::{
    IS_AUTHENTICATED_FULLY, IS_AUTHENTICATED_RECENTLY, IS_AUTHENTICATED_VERY_RECENTLY,
};
use symfony_security_core::authorization::voter::expression_voter::ExpressionVoter;
use symfony_security_core::authorization::voter::voter_interface::ACCESS_DENIED;
use symfony_security_core::authorization::voter::{
    AuthenticatedVoter, ClosureVoter, RoleVoter, Vote, Voter, VoterInterface, voter,
};
use symfony_security_core::authorization::{
    AccessDecision, AccessDecisionManager, AccessDecisionManagerInterface, AuthorizationChecker,
    AuthorizationCheckerInterface,
};
use symfony_security_core::exception::Class;
use symfony_security_core::user::InMemoryUser;

use crate::common::{RecordingLogger, collect_deprecations, kernel, mock_session};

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
    pub(crate) logger: Option<Arc<dyn LoggerInterface>>,
    pub(crate) re_authentication_entry_point: Option<Arc<dyn ReAuthenticationEntryPointInterface>>,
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
            logger: arguments.logger,
            re_authentication_entry_point: arguments.re_authentication_entry_point,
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

/// The one deprecation of a call, which names `method`.
fn assert_method_is_deprecated(method: &str, call: impl FnOnce()) {
    let ((), deprecations) = collect_deprecations(call);
    assert_eq!(
        vec![format!(
            "Since symfony/security-http 8.2: The \"Symfony\\Component\\Security\\Http\\Firewall\\ExceptionListener::{method}()\" method is deprecated and will be removed in 9.0, register \"onKernelException()\" on the \"kernel.exception\" event instead."
        )],
        deprecations
    );
}

#[test]
fn testRegisterIsDeprecated() {
    let listener = create_exception_listener(Arguments::default());
    let dispatcher = EventDispatcher::new();

    assert_method_is_deprecated("register", || listener.register(&dispatcher).unwrap());

    assert_eq!(1, dispatcher.get_listeners(KernelEvents::EXCEPTION).len());
}

#[test]
fn testUnregisterIsDeprecated() {
    let listener = create_exception_listener(Arguments::default());
    let dispatcher = EventDispatcher::new();
    let object: symfony_event_dispatcher::Object = listener.clone();
    dispatcher
        .add_listener(
            KernelEvents::EXCEPTION,
            Listener::Closure(Closure::from_method(object, "onKernelException")),
            1,
        )
        .unwrap();

    assert_method_is_deprecated("unregister", || listener.unregister(&dispatcher).unwrap());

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

/// `createEvent(new AuthenticationException(), null, $session)`.
fn create_event_with_session(
    exception: &Throwable,
    session: &Arc<dyn SessionInterface>,
) -> ExceptionEvent {
    let event = create_event(exception, kernel());
    event
        .get_request()
        .with_mut(|r| r.set_session(session.clone()));
    event
}

fn target_path(session: &Arc<dyn SessionInterface>) -> Value {
    session
        .get("_security.key.target_path", Value::Null)
        .unwrap()
}

#[test]
fn testTargetPathIsSavedForAnEntryPointThatStartsAnAuthentication() {
    let session = mock_session();
    let mut event = create_event_with_session(&shared(authentication_exception("")), &session);

    create_exception_listener(Arguments {
        authentication_entry_point: Some(create_entry_point(None)),
        ..Arguments::default()
    })
    .on_kernel_exception(&mut event)
    .unwrap();

    assert_eq!(Value::from("http://localhost/"), target_path(&session));
}

#[test]
fn testRedirectEntryPointSavesTheTargetPath() {
    let session = mock_session();
    let mut event = create_event_with_session(&shared(authentication_exception("")), &session);
    let http_utils = Arc::new(HttpUtils::default());

    create_exception_listener(Arguments {
        http_utils: Some(http_utils.clone()),
        authentication_entry_point: Some(Arc::new(RedirectAuthenticationEntryPoint::new(
            http_utils, "/login",
        ))),
        ..Arguments::default()
    })
    .on_kernel_exception(&mut event)
    .unwrap();

    assert_eq!(
        Some("http://localhost/login".to_owned()),
        event.get_response().unwrap().with(|r| r
            .redirect_target_url()
            .map(|url| url.to_string_lossy().into_owned()))
    );
    assert_eq!(Value::from("http://localhost/"), target_path(&session));
}

/// `createMock(FallbackAuthenticationEntryPointInterface::class)`.
struct FallbackEntryPoint(Arc<EntryPoint>);

impl AuthenticationEntryPointInterface for FallbackEntryPoint {
    fn start(&self, request: &RequestHandle, e: Option<&Error>) -> Result<Response, Throwable> {
        self.0.start(request, e)
    }

    fn is_fallback(&self) -> bool {
        true
    }
}

#[test]
fn testNoTargetPathIsSavedForAnEntryPointThatOnlyStandsIn() {
    let entry_point = create_entry_point(Some(response("", 401)));

    let session = mock_session();
    let mut event = create_event_with_session(&shared(authentication_exception("")), &session);

    create_exception_listener(Arguments {
        authentication_entry_point: Some(Arc::new(FallbackEntryPoint(entry_point.clone()))),
        ..Arguments::default()
    })
    .on_kernel_exception(&mut event)
    .unwrap();

    assert_eq!(1, entry_point.calls.load(Ordering::SeqCst));
    assert!(!session.is_started());
    assert_eq!(Value::Null, target_path(&session));
}

/// `voteOnAttribute()` of a [`NestingVoter`].
type NestedVote =
    fn(&dyn AccessDecisionManagerInterface, &TokenRef, &mut Vote) -> Result<bool, Error>;

/// `final class NestingVoter extends Voter`: a voter of the application,
/// which can check other attributes through the decision manager deciding
/// its own.
struct NestingVoter {
    attribute: &'static str,
    vote: NestedVote,
    decision_manager: Arc<OnceLock<Arc<AccessDecisionManager>>>,
}

impl Voter for NestingVoter {
    fn supports(&self, attribute: &Value, _: &Value) -> Result<bool, Error> {
        Ok(attribute.identical(&Value::from(self.attribute)))
    }

    fn vote_on_attribute(
        &self,
        _: &Value,
        _: &Value,
        token: &TokenRef,
        vote: Option<&mut Vote>,
    ) -> Result<bool, Error> {
        let decision_manager = self.decision_manager.get().expect("a decision manager");
        (self.vote)(
            &**decision_manager,
            token,
            vote.expect("the decision manager gives a vote"),
        )
    }
}

impl VoterInterface for NestingVoter {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        voter::vote(self, token, subject, attributes, vote)
    }

    fn name(&self) -> String {
        "NestingVoter".to_owned()
    }
}

fn wouter() -> symfony_security_core::user::UserRef {
    Arc::new(
        InMemoryUser::new(
            Some("wouter"),
            Some("password"),
            vec!["ROLE_USER".to_owned()],
            true,
        )
        .unwrap(),
    )
}

/// `new UsernamePasswordToken(new InMemoryUser('wouter', ...), 'key',
/// ['ROLE_USER'])`.
fn full_token() -> TokenRef {
    UsernamePasswordToken::new(wouter(), "key", vec!["ROLE_USER".to_owned()])
        .unwrap()
        .into_ref()
}

/// `new RememberMeToken(new InMemoryUser('wouter', ...), 'key')`.
fn remember_me_token() -> TokenRef {
    RememberMeToken::new(wouter(), "key").unwrap().into_ref()
}

fn storage_of(token: Option<TokenRef>) -> Arc<dyn TokenStorageInterface> {
    let token_storage = TokenStorage::new();
    token_storage.set_token(token).unwrap();
    Arc::new(token_storage)
}

/// `new AccessDeniedException($accessDecision->getMessage())` with the
/// attributes and the decision.
fn denied_exception(attributes: &[&str], access_decision: Option<AccessDecision>) -> Throwable {
    let message = access_decision
        .as_ref()
        .map_or_else(|| "Access Denied.".to_owned(), AccessDecision::get_message);
    denied_exception_of(
        attributes.iter().map(|a| Value::from(*a)).collect(),
        &message,
        access_decision,
    )
}

fn denied_exception_of(
    attributes: Vec<Value>,
    message: &str,
    access_decision: Option<AccessDecision>,
) -> Throwable {
    let mut exception = Error::access_denied(message);
    if let Class::AccessDenied(denied) = &mut exception.class {
        denied.attributes = attributes;
        denied.access_decision = access_decision;
    }
    shared(exception)
}

/// `decideFor($token, [$attribute], ...$voters)`.
fn decide_for(
    token: &TokenRef,
    attribute: &str,
    voters: &[(&'static str, NestedVote)],
) -> Throwable {
    let slot: Arc<OnceLock<Arc<AccessDecisionManager>>> = Arc::default();
    let mut all: Vec<Box<dyn VoterInterface>> = vec![
        Box::new(AuthenticatedVoter::new(Box::new(
            AuthenticationTrustResolver::default(),
        ))),
        Box::new(RoleVoter::default()),
    ];
    for (attribute, vote) in voters {
        all.push(Box::new(NestingVoter {
            attribute,
            vote: *vote,
            decision_manager: Arc::clone(&slot),
        }));
    }
    let decision_manager = Arc::new(AccessDecisionManager::new(all, None));
    slot.set(Arc::clone(&decision_manager))
        .ok()
        .expect("an empty slot");

    let mut access_decision = AccessDecision::default();
    access_decision.is_granted = decision_manager
        .decide_with(
            token,
            &[Value::from(attribute)],
            &Value::Null,
            Some(&mut access_decision),
            MultipleAttributes::Allow,
        )
        .unwrap();

    denied_exception(&[attribute], Some(access_decision))
}

/// `decide([$attribute], ...$voters)`.
fn decide(attribute: &str, voters: &[(&'static str, NestedVote)]) -> Throwable {
    decide_for(&full_token(), attribute, voters)
}

/// `createMock(ReAuthenticatingEntryPoint::class)`: counts the `start()`
/// calls, which answer `Log in`, and keeps the attribute of the request and
/// the token of each `startReAuthentication()` call.
struct ReAuthenticatingEntryPoint {
    answer: &'static str,
    started: AtomicUsize,
    re_authentications: Mutex<Vec<(Value, TokenRef)>>,
}

impl ReAuthenticatingEntryPoint {
    fn answering(answer: &'static str) -> Arc<Self> {
        Arc::new(Self {
            answer,
            started: AtomicUsize::new(0),
            re_authentications: Mutex::default(),
        })
    }

    /// The attribute of each `startReAuthentication()` call.
    fn attributes(&self) -> Vec<Value> {
        self.re_authentications
            .lock()
            .unwrap()
            .iter()
            .map(|(attribute, _)| attribute.clone())
            .collect()
    }
}

impl AuthenticationEntryPointInterface for ReAuthenticatingEntryPoint {
    fn start(&self, _: &RequestHandle, _: Option<&Error>) -> Result<Response, Throwable> {
        self.started.fetch_add(1, Ordering::SeqCst);
        Ok(response("Log in", 302))
    }

    fn as_re_authentication_entry_point(&self) -> Option<&dyn ReAuthenticationEntryPointInterface> {
        Some(self)
    }
}

impl ReAuthenticationEntryPointInterface for ReAuthenticatingEntryPoint {
    fn class(&self) -> &'static str {
        "ReAuthenticatingEntryPoint"
    }

    fn start_re_authentication(
        &self,
        request: &RequestHandle,
        token: &TokenRef,
    ) -> Result<Response, Throwable> {
        let attribute = request.with(re_authentication_attribute);
        self.re_authentications
            .lock()
            .unwrap()
            .push((attribute, Arc::clone(token)));
        Ok(response(self.answer, 200))
    }
}

fn re_authentication_attribute(request: &Request) -> Value {
    request.attributes().get(
        SecurityRequestAttributes::RE_AUTHENTICATION_ATTRIBUTE,
        Value::Null,
    )
}

/// The listener of a full fledged user, with a re-authentication entry
/// point.
fn full_fledged_arguments(entry_point: &Arc<ReAuthenticatingEntryPoint>) -> Arguments {
    Arguments {
        token_storage: Some(storage_of(Some(full_token()))),
        trust_resolver: Some(create_trust_resolver(true)),
        re_authentication_entry_point: Some(entry_point.clone()),
        ..Arguments::default()
    }
}

/// The exception starts one re-authentication, for `attribute`.
fn assert_starts_re_authentication(exception: &Throwable, answer: &'static str, attribute: &str) {
    let mut event = create_event(exception, kernel());
    let entry_point = ReAuthenticatingEntryPoint::answering(answer);

    let listener = create_exception_listener(full_fledged_arguments(&entry_point));
    listener.on_kernel_exception(&mut event).unwrap();

    assert_eq!(answer, content(event.get_response().unwrap()));
    assert_eq!(vec![Value::from(attribute)], entry_point.attributes());
}

fn assert_access_denied_http_exception(event: &ExceptionEvent) {
    assert!(symfony_http_kernel::exception::instance_of(
        &**event.get_throwable(),
        "Symfony\\Component\\HttpKernel\\Exception\\AccessDeniedHttpException"
    ));
}

/// The exception starts no re-authentication.
fn assert_starts_no_re_authentication(exception: &Throwable) -> ExceptionEvent {
    let mut event = create_event(exception, kernel());
    let entry_point = ReAuthenticatingEntryPoint::answering("never");

    let listener = create_exception_listener(full_fledged_arguments(&entry_point));
    listener.on_kernel_exception(&mut event).unwrap();

    assert_eq!(0, entry_point.attributes().len());
    assert_access_denied_http_exception(&event);
    event
}

#[test]
fn testReAuthenticationEntryPointStartsOnAStaleAuthentication() {
    assert_starts_re_authentication(
        &decide(IS_AUTHENTICATED_RECENTLY, &[]),
        "Confirm your password",
        IS_AUTHENTICATED_RECENTLY,
    );
}

#[test]
fn testReAuthenticationEntryPointStartsWhenAVeryRecentAuthenticationIsRequired() {
    assert_starts_re_authentication(
        &decide(IS_AUTHENTICATED_VERY_RECENTLY, &[]),
        "Confirm your password",
        IS_AUTHENTICATED_VERY_RECENTLY,
    );
}

#[test]
fn testTheDeniedAttributeIsNamedOnTheRequestStartingTheReAuthentication() {
    let mut event = create_event(&decide(IS_AUTHENTICATED_VERY_RECENTLY, &[]), kernel());
    let entry_point = ReAuthenticatingEntryPoint::answering("Confirm your password");

    let listener = create_exception_listener(full_fledged_arguments(&entry_point));
    listener.on_kernel_exception(&mut event).unwrap();

    // the entry point saw it already, and it stays on the request
    assert_eq!(
        vec![Value::from(IS_AUTHENTICATED_VERY_RECENTLY)],
        entry_point.attributes()
    );
    assert_eq!(
        Value::from(IS_AUTHENTICATED_VERY_RECENTLY),
        event.get_request().with(re_authentication_attribute)
    );
    assert_eq!(
        "Confirm your password",
        content(event.get_response().unwrap())
    );
}

#[test]
fn testTheFirewallEntryPointIsUsedWhenItCanReAuthenticate() {
    let mut event = create_event(&decide(IS_AUTHENTICATED_RECENTLY, &[]), kernel());

    // an entry point implementing both contracts needs no extra configuration; one
    // that only implements AuthenticationEntryPointInterface is never picked up,
    // which is what stops a plain login page from looping
    let entry_point = ReAuthenticatingEntryPoint::answering("Confirm your password");

    let listener = create_exception_listener(Arguments {
        token_storage: Some(storage_of(Some(full_token()))),
        trust_resolver: Some(create_trust_resolver(true)),
        authentication_entry_point: Some(entry_point.clone()),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert_eq!(1, entry_point.attributes().len());
    assert_eq!(
        "Confirm your password",
        content(event.get_response().unwrap())
    );
}

#[test]
fn testAPlainFirewallEntryPointIsNotUsedToReAuthenticate() {
    let mut event = create_event(&decide(IS_AUTHENTICATED_RECENTLY, &[]), kernel());

    let entry_point = create_entry_point(None);

    let listener = create_exception_listener(Arguments {
        token_storage: Some(storage_of(Some(full_token()))),
        trust_resolver: Some(create_trust_resolver(true)),
        authentication_entry_point: Some(entry_point.clone()),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert_eq!(0, entry_point.calls.load(Ordering::SeqCst));
    assert_access_denied_http_exception(&event);
}

#[test]
fn testReAuthenticationEntryPointIsNotStartedForAnUnrelatedDenial() {
    let event = assert_starts_no_re_authentication(&decide("ROLE_ADMIN", &[]));

    assert!(!event.get_request().with(|r| {
        r.attributes()
            .has(SecurityRequestAttributes::RE_AUTHENTICATION_ATTRIBUTE)
    }));
}

/// A voter's closure that asks for a re-authentication.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a voter's closure"
)]
fn request_passkey(
    _: &dyn AccessDecisionManagerInterface,
    _: &TokenRef,
    vote: &mut Vote,
) -> Result<bool, Error> {
    vote.request_re_authentication("IS_PASSKEY");

    Ok(false)
}

#[test]
fn testAnAttributeOfTheApplicationStartsTheReAuthenticationWhenItsVoterSaysSo() {
    assert_starts_re_authentication(
        &decide("IS_PASSKEY", &[("IS_PASSKEY", request_passkey)]),
        "Use your passkey",
        "IS_PASSKEY",
    );
}

#[test]
fn testAVoterCheckingARoleFirstStillStartsTheReAuthentication() {
    let exception = decide(
        "IS_PASSKEY",
        &[("IS_PASSKEY", |decision_manager, token, vote| {
            if decision_manager.decide(token, &[Value::from("ROLE_ADMIN")], &Value::Null, None)? {
                return Ok(true);
            }

            vote.request_re_authentication("IS_PASSKEY");

            Ok(false)
        })],
    );

    assert_starts_re_authentication(&exception, "Use your passkey", "IS_PASSKEY");
}

#[test]
fn testAFlagFromACheckNestedInAVoterDoesNotStartTheReAuthentication() {
    let exception = decide(
        "CAN_DELETE_ACCOUNT",
        &[("CAN_DELETE_ACCOUNT", |decision_manager, token, _| {
            decision_manager.decide(
                token,
                &[Value::from(IS_AUTHENTICATED_RECENTLY)],
                &Value::Null,
                None,
            )?;

            Ok(false)
        })],
    );

    assert_starts_no_re_authentication(&exception);
}

#[test]
fn testADenialWhoseVoteRequestedNoReAuthenticationIsLogged() {
    let exception = decide("IS_PASSKEY", &[("IS_PASSKEY", |_, _, _| Ok(false))]);
    let mut event = create_event(&exception, kernel());

    let logger = Arc::new(RecordingLogger::default());
    let entry_point = ReAuthenticatingEntryPoint::answering("never");

    let listener = create_exception_listener(Arguments {
        logger: Some(logger.clone()),
        ..full_fledged_arguments(&entry_point)
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert_eq!(0, entry_point.attributes().len());
    let records = logger.records.lock().unwrap();
    let (_, _, context) = records
        .iter()
        .find(|(level, message, _)| {
            *level == LogLevel::Debug
                && message
                    == "Access denied, the user is neither anonymous, nor remember-me, nor asked to re-authenticate."
        })
        .expect("a record");
    let [(name, ContextValue::Exception(e))] = &context[..] else {
        panic!("{context:?}");
    };
    assert_eq!("exception", name);
    assert!(same(e, &exception));
}

/// `provideCompositeAttributes()`.
fn composite_attribute(case: &str) -> Value {
    if case == "allow_if" {
        return symfony_expression_language::expression::Expression::object(
            "is_granted('ROLE_USER') and is_recently_authenticated()",
        );
    }

    php2rs_compatibility_tools::value::object::Closure::object(|arguments| {
        let context = arguments[0]
            .as_object()
            .and_then(|context| context.downcast_ref::<IsGrantedContext>())
            .expect("a context");
        Value::Bool(
            context
                .is_granted(&Value::from("ROLE_USER"), &Value::Null)
                .unwrap()
                && context.is_authenticated_recently().unwrap(),
        )
    })
}

#[rstest]
#[case::allow_if("allow_if")]
#[case::closure("closure")]
fn testACheckMadeByAnExpressionOrAClosureStartsTheReAuthenticationItsVoteRequested(
    #[case] case: &str,
) {
    let slot: Arc<OnceLock<Arc<AuthorizationChecker>>> = Arc::default();
    let voter_slot = Arc::clone(&slot);
    let decision_manager = AccessDecisionManager::with_voters(
        Voters::Iterable(Box::new(move || {
            let checker: Arc<dyn AuthorizationCheckerInterface> =
                voter_slot.get().expect("the checker").clone();
            Ok(vec![
                Box::new(AuthenticatedVoter::new(Box::new(
                    AuthenticationTrustResolver::default(),
                ))) as Box<dyn VoterInterface>,
                Box::new(RoleVoter::default()),
                Box::new(ExpressionVoter::new(
                    Arc::new(expression_language(None, &[]).expect("an expression language")),
                    None,
                    AuthorizationCheckerObject::value("AuthorizationChecker", checker.clone()),
                    None,
                )),
                Box::new(ClosureVoter::new(checker, IsGrantedContext::object)),
            ])
        })),
        None,
    );
    let authorization_checker = Arc::new(AuthorizationChecker::new(
        storage_of(Some(full_token())),
        Arc::new(decision_manager),
    ));
    slot.set(Arc::clone(&authorization_checker))
        .ok()
        .expect("an empty slot");

    let attribute = composite_attribute(case);
    let mut access_decision = AccessDecision::default();
    access_decision.is_granted = authorization_checker
        .is_granted(&attribute, &Value::Null, Some(&mut access_decision))
        .unwrap();
    let message = access_decision.get_message();
    let exception = denied_exception_of(vec![attribute], &message, Some(access_decision));

    assert_starts_re_authentication(
        &exception,
        "Confirm your password",
        IS_AUTHENTICATED_RECENTLY,
    );
}

#[rstest]
#[case::fully(IS_AUTHENTICATED_FULLY, &[])]
#[case::recently(IS_AUTHENTICATED_RECENTLY, &[])]
#[case::an_attribute_of_the_application("IS_PASSKEY", &[("IS_PASSKEY", request_passkey as NestedVote)])]
fn testARememberedUserIsAskedToReAuthenticateWhenTheVoteAsksForIt(
    #[case] attribute: &str,
    #[case] voters: &[(&'static str, NestedVote)],
) {
    let token = remember_me_token();
    let session = mock_session();
    let mut event = create_event_with_session(&decide_for(&token, attribute, voters), &session);

    let entry_point = ReAuthenticatingEntryPoint::answering("Confirm your password");

    create_exception_listener(Arguments {
        token_storage: Some(storage_of(Some(token.clone()))),
        trust_resolver: Some(Arc::new(AuthenticationTrustResolver::default())),
        authentication_entry_point: Some(entry_point.clone()),
        ..Arguments::default()
    })
    .on_kernel_exception(&mut event)
    .unwrap();

    assert_eq!(
        "Confirm your password",
        content(event.get_response().unwrap())
    );
    assert_eq!(Value::from("http://localhost/"), target_path(&session));
    let re_authentications = entry_point.re_authentications.lock().unwrap();
    assert_eq!(1, re_authentications.len());
    assert_eq!(Value::from(attribute), re_authentications[0].0);
    assert!(Arc::ptr_eq(&token, &re_authentications[0].1));
}

/// The login starts, and no re-authentication.
fn assert_login_starts(
    token: Option<TokenRef>,
    trust_resolver: Arc<dyn AuthenticationTrustResolverInterface>,
    exception: &Throwable,
) {
    let mut event = create_event(exception, kernel());
    let entry_point = ReAuthenticatingEntryPoint::answering("never");

    create_exception_listener(Arguments {
        token_storage: Some(storage_of(token)),
        trust_resolver: Some(trust_resolver),
        authentication_entry_point: Some(entry_point.clone()),
        ..Arguments::default()
    })
    .on_kernel_exception(&mut event)
    .unwrap();

    assert_eq!("Log in", content(event.get_response().unwrap()));
    assert_eq!(1, entry_point.started.load(Ordering::SeqCst));
    assert_eq!(0, entry_point.attributes().len());
}

#[rstest]
#[case::a_role_the_remembered_user_lacks(Some(remember_me_token()), "ROLE_ADMIN")]
#[case::fully_when_anonymous(None, IS_AUTHENTICATED_FULLY)]
#[case::recently_when_anonymous(None, IS_AUTHENTICATED_RECENTLY)]
fn testTheLoginStartsWhenNoReAuthenticationCanCureTheDenial(
    #[case] token: Option<TokenRef>,
    #[case] attribute: &str,
) {
    let exception = decide_for(
        &token.clone().unwrap_or_else(NullToken::new_ref),
        attribute,
        &[],
    );

    assert_login_starts(
        token,
        Arc::new(AuthenticationTrustResolver::default()),
        &exception,
    );
}

/// An `AuthenticationTrustResolver` for which no token is full fledged.
#[derive(Default)]
struct NeverFullFledged(AuthenticationTrustResolver);

impl AuthenticationTrustResolverInterface for NeverFullFledged {
    fn is_authenticated(&self, token: Option<&dyn TokenInterface>) -> bool {
        self.0.is_authenticated(token)
    }

    fn is_remember_me(&self, token: Option<&dyn TokenInterface>) -> bool {
        self.0.is_remember_me(token)
    }

    fn is_full_fledged(&self, _: Option<&dyn TokenInterface>) -> bool {
        false
    }
}

#[test]
fn testOnlyARememberMeTokenIsAskedToReAuthenticateAmongTheTokensThatAreNotFullFledged() {
    // such as a token waiting for a second factor, which proving the password again does not cure
    assert_login_starts(
        Some(full_token()),
        Arc::new(NeverFullFledged::default()),
        &decide(IS_AUTHENTICATED_RECENTLY, &[]),
    );
}

#[test]
fn testReAuthenticationEntryPointIsNotStartedWithoutTheDecision() {
    assert_starts_no_re_authentication(&denied_exception(&[IS_AUTHENTICATED_RECENTLY], None));
}

#[test]
fn testReAuthenticationEntryPointIsNotStartedWhenAnotherAttributeMayHaveFailed() {
    // an access_control rule is decided on all of its roles at once, so this denial
    // does not say which attribute failed and re-authenticating may not help
    let mut vote = Vote::default();
    vote.result = ACCESS_DENIED;
    vote.request_re_authentication(IS_AUTHENTICATED_RECENTLY);
    let access_decision = AccessDecision {
        votes: vec![vote],
        ..AccessDecision::default()
    };

    assert_starts_no_re_authentication(&denied_exception(
        &[IS_AUTHENTICATED_RECENTLY, "ROLE_ADMIN"],
        Some(access_decision),
    ));
}

/// An exception object that PHP-style code made of an application's class
/// below `$parent`, as PHP gives it its message.
#[derive(Debug)]
struct OwnException {
    parent: &'static str,
    message: &'static str,
}

impl PhpObject for OwnException {
    fn class(&self) -> &'static str {
        "App\\OwnException"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [self.parent, "RuntimeException", "Exception", "Throwable"].contains(&class)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "getMessage").then(|| Ok(self.message.into()))
    }
}

/// `throw new App\OwnException('Not you')`, a class below `$parent`.
fn own_exception(parent: &'static str) -> Throwable {
    let message = "Not you";
    Arc::new(Thrown::from_object(new_object(OwnException {
        parent,
        message,
    })))
}

#[test]
fn an_own_access_denied_exception_answers_403() {
    let exception =
        own_exception("Symfony\\Component\\Security\\Core\\Exception\\AccessDeniedException");
    let mut event = create_event(&exception, kernel());
    let listener = create_exception_listener(Arguments {
        trust_resolver: Some(create_trust_resolver(true)),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();
    assert_previous(&event, &exception);
}

#[rstest]
#[case::access_denied("AccessDeniedException")]
#[case::authentication("AuthenticationException")]
fn an_own_exception_starts_the_sign_in(#[case] parent: &str) {
    let parent = format!("Symfony\\Component\\Security\\Core\\Exception\\{parent}");
    let mut event = create_event(&own_exception(parent.leak()), kernel());
    let listener = create_exception_listener(Arguments {
        trust_resolver: Some(create_trust_resolver(false)),
        authentication_entry_point: Some(create_entry_point(None)),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();
    assert_eq!("OK", content(event.get_response().unwrap()));
}

/// `(new Response($content))->setPublic()`.
fn public_response(content: &str) -> Response {
    let mut response = response(content, 200);
    response.set_public().unwrap();
    response
}

/// The event has the public response of the test, now private.
fn assert_private(event: &ExceptionEvent, expected_content: &str) {
    let response = event.get_response().unwrap();
    assert_eq!(expected_content, content(response));
    let directives = response
        .with(|r| ["private", "public"].map(|name| r.headers().has_cache_control_directive(name)));
    assert_eq!([true, false], directives);
}

#[test]
fn testResponseOfTheEntryPointIsPrivate() {
    let mut event = create_event(&shared(authentication_exception("")), kernel());
    let listener = create_exception_listener(Arguments {
        authentication_entry_point: Some(create_entry_point(Some(public_response("Login")))),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert_private(&event, "Login");
}

struct PublicAccessDeniedHandler;

impl AccessDeniedHandlerInterface for PublicAccessDeniedHandler {
    fn handle(&self, _: &RequestHandle, _: &Error) -> Result<Option<Response>, Throwable> {
        Ok(Some(public_response("Denied")))
    }
}

#[test]
fn testResponseOfTheAccessDeniedHandlerIsPrivate() {
    let mut event = create_event(&shared(access_denied_exception("")), kernel());
    let listener = create_exception_listener(Arguments {
        trust_resolver: Some(create_trust_resolver(true)),
        access_denied_handler: Some(Arc::new(PublicAccessDeniedHandler)),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert_private(&event, "Denied");
}

struct PublicKernel;

impl HttpKernelInterface for PublicKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(public_response("Denied")))
    }
}

#[test]
fn testResponseOfTheErrorPageIsPrivate() {
    let mut event = create_event(&shared(access_denied_exception("")), Arc::new(PublicKernel));
    let listener = create_exception_listener(Arguments {
        trust_resolver: Some(create_trust_resolver(true)),
        error_page: Some("/error".to_owned()),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();

    assert_private(&event, "Denied");
}

#[test]
fn testResponseOfTheLazyFirewallIsPrivate() {
    let response = Handle::new(public_response("Login"));
    let mut event = create_event(&shared(Error::lazy_response(response.clone())), kernel());
    let listener = create_exception_listener(Arguments::default());
    listener.on_kernel_exception(&mut event).unwrap();

    assert!(event.get_response().unwrap().same(&response));
    assert_private(&event, "Login");
}

/// `createMock(ReAuthenticationEntryPointInterface::class)` whose
/// `startReAuthentication()` gives this result.
struct ReAuthenticationAnswer<F>(F);

impl<F: Fn() -> Result<Response, Throwable> + Send + Sync> ReAuthenticationEntryPointInterface
    for ReAuthenticationAnswer<F>
{
    fn class(&self) -> &'static str {
        "ReAuthenticationAnswer"
    }

    fn start_re_authentication(
        &self,
        _: &RequestHandle,
        _: &TokenRef,
    ) -> Result<Response, Throwable> {
        (self.0)()
    }
}

/// The event of a denied `IS_AUTHENTICATED_RECENTLY`, after the listener
/// with a re-authentication entry point that gives `answer`.
fn re_authentication_event(
    answer: impl Fn() -> Result<Response, Throwable> + Send + Sync + 'static,
) -> ExceptionEvent {
    let mut event = create_event(&decide(IS_AUTHENTICATED_RECENTLY, &[]), kernel());
    let listener = create_exception_listener(Arguments {
        token_storage: Some(storage_of(Some(full_token()))),
        trust_resolver: Some(create_trust_resolver(true)),
        re_authentication_entry_point: Some(Arc::new(ReAuthenticationAnswer(answer))),
        ..Arguments::default()
    });
    listener.on_kernel_exception(&mut event).unwrap();
    event
}

#[test]
fn testResponseOfTheReAuthenticationEntryPointIsPrivate() {
    let event = re_authentication_event(|| Ok(public_response("Confirm your password")));

    assert_private(&event, "Confirm your password");
}

#[test]
fn testAnExceptionOfTheReAuthenticationEntryPointIsHandled() {
    let exception = shared(authentication_exception("The provider cannot be reached."));
    let thrown = Arc::clone(&exception);
    let event = re_authentication_event(move || Err(Arc::clone(&thrown)));

    assert!(event.get_response().is_none());
    assert!(same(&exception, event.get_throwable()));
}
