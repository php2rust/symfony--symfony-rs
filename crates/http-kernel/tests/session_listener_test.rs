//! Port of Symfony\Component\HttpKernel\Tests\EventListener\SessionListenerTest.php.
//!
//! The mocked `Session` is [`MockSession`]: it returns what the test
//! configures (PHPUnit's defaults otherwise: `''`, `false`, `0`) and counts
//! the calls that `expects()` checks; `isEmpty()` is `false`, as a mock's
//! is. The mocked `SessionFactory` is [`MockSessionFactory`]. PHP's
//! native session is per thread, so each test runs as in
//! `#[RunInSeparateProcess]`; the data provider's cases run in threads of
//! their own. The native tests get a save path of their own
//! ([`SavePath`]).
//!
//! `testOnlyTriggeredOnMainRequest` mocks `RequestEvent`
//! (`getRequest()` never called): here a sub-request's event, and its
//! request has no session factory after. `testSessionIsSet`'s
//! `NativeSessionStorage` mock is never used, so it is left out.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/SessionListenerTest.php

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use php2rs_compatibility_tools::value::path::from_path;
use php2rs_compatibility_tools::value::{
    Handle, Key, PhpArray, PhpObject, PhpString, Thrown, Value, clock, php_array,
};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::event::{RequestEvent, ResponseEvent};
use php2rs_rustfony_http_kernel::exception::{Throwable, instance_of};
use php2rs_rustfony_http_kernel::http_kernel::HttpKernelInterface;
use php2rs_rustfony_http_kernel::session_listener::{
    AbstractSessionListener, NO_AUTO_CACHE_CONTROL_HEADER, SessionListener, SessionResult,
    SessionSource,
};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_foundation::cookie::Cookie;
use symfony_http_foundation::exception::{Class, Error, Result as FoundationResult};
use symfony_http_foundation::header_bag::Cookies;
use symfony_http_foundation::php_session::{
    self, SessionVar, Status, ini_set, session_abort, session_start, session_write_close,
};
use symfony_http_foundation::request::{Duplicate, Parameters, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::session_bag_interface::SessionBagInterface;
use symfony_http_foundation::session::session_factory::SessionFactory;
use symfony_http_foundation::session::session_factory_interface::SessionFactoryInterface;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::storage::metadata_bag::MetadataBag;
use symfony_http_foundation::session::storage::native_session_storage::NativeSessionStorage;
use symfony_http_foundation::session::storage::native_session_storage_factory::NativeSessionStorageFactory;
use symfony_http_foundation::session::storage::php_bridge_session_storage_factory::PhpBridgeSessionStorageFactory;
use symfony_http_foundation::session::storage::session_storage_factory_interface::SessionStorageFactoryInterface;
use symfony_http_foundation::session::storage::session_storage_interface::SessionStorageInterface;
use symfony_http_foundation::session_object::{SESSION_FACTORY, SessionFactoryObject};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

const UNEXPECTED_SESSION_USAGE: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\UnexpectedSessionUsageException";

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

/// The calls a [`MockSession`] counts.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Calls {
    get_usage_index: usize,
    get_id: usize,
    get_name: usize,
    save: usize,
}

/// `$this->createMock(Session::class)`.
#[derive(Debug, Default)]
struct MockSession {
    /// `getUsageIndex()`'s `willReturn(...)` values, in turn.
    usage_indexes: Vec<i64>,
    id: &'static str,
    name: &'static str,
    started: bool,
    calls: Mutex<Calls>,
}

impl MockSession {
    fn calls(&self) -> Calls {
        *self.calls.lock().unwrap()
    }

    fn count(&self, f: impl FnOnce(&mut Calls) -> usize) -> usize {
        f(&mut self.calls.lock().unwrap())
    }
}

impl SessionInterface for MockSession {
    fn start(&self) -> FoundationResult<bool> {
        Ok(false)
    }

    fn get_id(&self) -> String {
        self.count(|c| {
            c.get_id += 1;
            c.get_id
        });
        self.id.to_owned()
    }

    fn set_id(&self, _: &str) -> FoundationResult<()> {
        Ok(())
    }

    fn get_name(&self) -> String {
        self.count(|c| {
            c.get_name += 1;
            c.get_name
        });
        self.name.to_owned()
    }

    fn set_name(&self, _: &str) -> FoundationResult<()> {
        Ok(())
    }

    fn invalidate(&self, _: Option<i64>) -> FoundationResult<bool> {
        Ok(false)
    }

    fn migrate(&self, _: bool, _: Option<i64>) -> FoundationResult<bool> {
        Ok(false)
    }

    fn save(&self) -> FoundationResult<()> {
        self.count(|c| {
            c.save += 1;
            c.save
        });
        Ok(())
    }

    fn has(&self, _: &str) -> FoundationResult<bool> {
        Ok(false)
    }

    fn get(&self, _: &str, _: Value) -> FoundationResult<Value> {
        Ok(Value::Null)
    }

    fn set(&self, _: &str, _: Value) -> FoundationResult<()> {
        Ok(())
    }

    fn all(&self) -> FoundationResult<PhpArray> {
        Ok(PhpArray::new())
    }

    fn replace(&self, _: &PhpArray) -> FoundationResult<()> {
        Ok(())
    }

    fn remove(&self, _: &str) -> FoundationResult<Value> {
        Ok(Value::Null)
    }

    fn clear(&self) -> FoundationResult<()> {
        Ok(())
    }

    fn is_started(&self) -> bool {
        self.started
    }

    fn register_bag(&self, _: Arc<dyn SessionBagInterface>) -> FoundationResult<()> {
        Ok(())
    }

    fn get_bag(&self, name: &str) -> FoundationResult<Arc<dyn SessionBagInterface>> {
        Err(Error::new(
            Class::PhpInvalidArgument,
            format!("The mock has no bag \"{name}\"."),
        ))
    }

    fn get_metadata_bag(&self) -> Arc<MetadataBag> {
        Arc::new(MetadataBag::default())
    }

    fn session_usage_index(&self) -> Option<i64> {
        let n = self.count(|c| {
            c.get_usage_index += 1;
            c.get_usage_index
        });
        Some(
            self.usage_indexes
                .get(n - 1)
                .or_else(|| self.usage_indexes.last())
                .copied()
                .unwrap_or(0),
        )
    }

    fn session_is_empty(&self) -> Option<bool> {
        Some(false)
    }
}

/// `$this->createMock(SessionFactory::class)` whose `createSession()`
/// returns the session.
#[derive(Debug)]
struct MockSessionFactory {
    session: Arc<MockSession>,
    create_session: AtomicUsize,
}

impl MockSessionFactory {
    fn new(session: &Arc<MockSession>) -> Arc<Self> {
        Arc::new(Self {
            session: Arc::clone(session),
            create_session: AtomicUsize::new(0),
        })
    }

    fn calls(&self) -> usize {
        self.create_session.load(Ordering::Relaxed)
    }
}

impl SessionFactoryInterface for MockSessionFactory {
    fn create_session(&self) -> FoundationResult<Arc<dyn SessionInterface>> {
        self.create_session.fetch_add(1, Ordering::Relaxed);
        Ok(self.session.clone())
    }
}

/// A mock object whose methods are counted (`LoggerInterface`,
/// `RequestDataCollector`).
#[derive(Debug)]
struct MockObject {
    class: &'static str,
    calls: Mutex<Vec<String>>,
}

impl MockObject {
    fn new(class: &'static str) -> Arc<Self> {
        Arc::new(Self {
            class,
            calls: Mutex::new(Vec::new()),
        })
    }

    fn calls(&self, method: &str) -> usize {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|m| *m == method)
            .count()
    }
}

impl PhpObject for MockObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        self.calls.lock().unwrap().push(name.to_owned());
        Some(Ok(Value::Null))
    }
}

/// The save path of a native test: `session.save_handler` `files` in a
/// directory of its own, removed when dropped.
struct SavePath {
    dir: PathBuf,
}

static NEXT_SAVE_PATH: AtomicUsize = AtomicUsize::new(0);

impl SavePath {
    fn set_up() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "symfony-rs-session-listener-{}-{}",
            std::process::id(),
            NEXT_SAVE_PATH.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::create_dir_all(&dir);
        ini_set("save_handler", "files");
        ini_set("save_path", from_path(&dir));
        Self { dir }
    }
}

impl Drop for SavePath {
    fn drop(&mut self) {
        let _ = session_write_close();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn kernel() -> Arc<dyn HttpKernelInterface> {
    Arc::new(StubKernel)
}

fn request_event(request: &RequestHandle, request_type: i64) -> RequestEvent {
    RequestEvent::new(kernel(), request.clone(), Some(request_type))
}

/// `$listener->onKernelResponse(new ResponseEvent(..., MAIN_REQUEST, $response))`.
fn on_kernel_response(
    listener: &SessionListener,
    request: &RequestHandle,
    response: &ResponseHandle,
) -> Result<(), Throwable> {
    let mut event = ResponseEvent::new(
        kernel(),
        request.clone(),
        MAIN_REQUEST,
        response.clone(),
        None,
    );
    listener.on_kernel_response(&mut event)
}

fn new_request() -> RequestHandle {
    Handle::new(Request::default())
}

fn request_with_server(server: PhpArray) -> RequestHandle {
    Handle::new(
        Request::new(Parameters {
            server,
            ..Parameters::default()
        })
        .unwrap(),
    )
}

fn new_response() -> ResponseHandle {
    Handle::new(Response::default())
}

/// `new Container()` with the services.
fn container(services: Vec<(&str, Value)>) -> Arc<Container> {
    let container = Container::new(None);
    for (id, service) in services {
        container.set(id, Some(service)).unwrap();
    }
    container
}

fn listener(container: &Arc<Container>, debug: bool) -> SessionListener {
    SessionListener::new(Some(container.clone()), debug, PhpArray::new())
}

fn session_factory(factory: Arc<dyn SessionFactoryInterface>) -> Value {
    SessionFactoryObject::value(SESSION_FACTORY, factory)
}

/// `$container->set('session_factory', $sessionFactory)` with a mock.
fn container_with_factory(factory: &Arc<MockSessionFactory>) -> Arc<Container> {
    container(vec![("session_factory", session_factory(factory.clone()))])
}

fn set_session(request: &RequestHandle, session: &Arc<MockSession>) {
    let session: Arc<dyn SessionInterface> = session.clone();
    request.with_mut(|r| r.set_session(session));
}

fn get_session(request: &RequestHandle) -> Arc<dyn SessionInterface> {
    request.with_mut(Request::get_session).unwrap()
}

fn same_session(a: &Arc<dyn SessionInterface>, b: &Arc<dyn SessionInterface>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

fn is_mock(session: &Arc<dyn SessionInterface>, mock: &Arc<MockSession>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(session), Arc::as_ptr(mock))
}

/// `$response->headers->getCookies()`.
fn cookies(response: &ResponseHandle) -> Vec<Cookie> {
    match response.with(|r| r.headers().get_cookies("flat")).unwrap() {
        Cookies::Flat(cookies) => cookies,
        Cookies::Array(_) => Vec::new(),
    }
}

fn has_header(response: &ResponseHandle, name: &str) -> bool {
    response.with(|r| r.headers().has(name))
}

fn has_directive(response: &ResponseHandle, name: &str) -> bool {
    response.with(|r| r.headers().has_cache_control_directive(name))
}

fn directive(response: &ResponseHandle, name: &str) -> Value {
    response.with(|r| r.headers().get_cache_control_directive(name))
}

fn header(response: &ResponseHandle, name: &str) -> Option<String> {
    response
        .with(|r| r.headers().get(name, None))
        .map(|v| v.to_string_lossy().into_owned())
}

/// `assertLessThanOrEqual(new \DateTimeImmutable('now', UTC), new
/// \DateTimeImmutable($response->headers->get('Expires')))`.
fn expires_is_not_after_now(response: &ResponseHandle) -> bool {
    let expires = response.with(Response::get_expires).unwrap().unwrap();
    expires.timestamp() <= clock::time()
}

fn set_no_auto_cache_control(response: &ResponseHandle) {
    response.with_mut(|r| {
        r.set_shared_max_age(60).unwrap();
        r.headers_mut()
            .set(NO_AUTO_CACHE_CONTROL_HEADER.as_bytes(), "true", true)
            .unwrap();
    });
}

/// `createListener($request, $sessionFactory)`: a listener over a real
/// `SessionFactory` whose request stack holds a new request (not
/// `$request`, as upstream's).
fn create_listener(storage_factory: Arc<dyn SessionStorageFactoryInterface>) -> SessionListener {
    let request_stack = RequestStack::new([]);
    request_stack.push(new_request());

    let factory = SessionFactory::new(request_stack.clone(), storage_factory, None, None);

    let container = container(vec![
        ("request_stack", RequestStackObject::value(request_stack)),
        ("session_factory", session_factory(Arc::new(factory))),
    ]);

    listener(&container, false)
}

fn native_factory() -> Arc<dyn SessionStorageFactoryInterface> {
    Arc::new(NativeSessionStorageFactory::new(
        PhpArray::new(),
        None,
        None,
        false,
    ))
}

/// The session factory of a request is in that request, so it must not keep
/// the request: a request that never asks for its session (such as one that
/// no route matches) would never be freed.
#[test]
fn a_request_that_does_not_use_its_session_is_freed() {
    let container = container(vec![]);
    let request = new_request();
    listener(&container, false).on_kernel_request(&request_event(&request, MAIN_REQUEST));
    assert!(request.with(|r| r.has_session(false)));

    let freed = request.downgrade();
    drop(request);
    assert!(freed.upgrade().is_none());
}

/// With `cookie_secure: auto`, the storage factory reads the main request
/// while the `getSession()` of that request runs.
#[test]
fn secure_cookie_of_a_secure_main_request() {
    for (https, secure) in [("on", true), ("off", false)] {
        thread::spawn(move || {
            let request = request_with_server(php_array!["HTTPS" => https]);
            let storage_factory =
                NativeSessionStorageFactory::new(PhpArray::new(), None, None, true);
            let factory = SessionFactory::new(
                RequestStack::new([request.clone()]),
                Arc::new(storage_factory),
                None,
                None,
            );
            let container = container(vec![(
                "session_factory",
                session_factory(Arc::new(factory)),
            )]);
            listener(&container, false).on_kernel_request(&request_event(&request, MAIN_REQUEST));

            get_session(&request);
            let params = php_session::session_get_cookie_params();
            assert_eq!(Some(&Value::from(secure)), params.get(&Key::from("secure")));
        })
        .join()
        .unwrap();
    }
}

/// `$_SESSION[$key] = $value`.
fn set_session_var(key: &str, value: Value) {
    php_session::with_session_var(|var| match var {
        SessionVar::Array(data) => data.assign(Key::from(key), value),
        _ => {
            *var = SessionVar::from_value(Value::Array(php_array![key => value]));
        }
    });
}

/// `$_SESSION`.
fn session_var() -> Option<Value> {
    php_session::with_session_var(|var| var.to_value())
}

/// `createValidSessionId()`.
fn create_valid_session_id() -> String {
    session_start().unwrap();
    let session_id = php_session::session_id().to_string_lossy().into_owned();
    set_session_var("some", Value::string("value"));
    session_write_close().unwrap();
    php_session::with_session_var(|var| {
        *var = SessionVar::from_value(Value::Array(PhpArray::new()));
    });
    session_abort().unwrap();

    session_id
}

/// `session_set_cookie_params(0, $path, $domain, $secure, $httponly)`:
/// `null` leaves the setting as it is.
fn session_set_cookie_params(
    path: Option<&str>,
    domain: Option<&str>,
    secure: Option<bool>,
    http_only: Option<bool>,
) {
    let flag = |on: bool| if on { "1" } else { "0" };
    ini_set("cookie_lifetime", "0");
    if let Some(path) = path {
        ini_set("cookie_path", path);
    }
    if let Some(domain) = domain {
        ini_set("cookie_domain", domain);
    }
    if let Some(secure) = secure {
        ini_set("cookie_secure", flag(secure));
    }
    if let Some(http_only) = http_only {
        ini_set("cookie_httponly", flag(http_only));
    }
}

/// One case of `provideSessionOptions()`.
struct SessionOptionsCase {
    name: &'static str,
    samesite: Option<&'static str>,
    path: Option<&'static str>,
    domain: Option<&'static str>,
    secure: Option<bool>,
    http_only: Option<bool>,
    session_options: PhpArray,
    /// path, domain, secure, httponly, samesite; `None` for no cookie.
    expected: Option<(&'static str, &'static str, bool, bool, &'static str)>,
}

#[expect(
    clippy::too_many_lines,
    reason = "the data provider's nine cases, as upstream lists them"
)]
fn provide_session_options() -> Vec<SessionOptionsCase> {
    let case = |name| SessionOptionsCase {
        name,
        samesite: None,
        path: None,
        domain: None,
        secure: None,
        http_only: None,
        session_options: PhpArray::new(),
        expected: None,
    };
    vec![
        SessionOptionsCase {
            samesite: Some("strict"),
            session_options: php_array![
                "cookie_path" => "/test/",
                "cookie_domain" => "",
                "cookie_secure" => true,
                "cookie_httponly" => true,
            ],
            expected: Some(("/test/", "", true, true, "strict")),
            ..case("set_samesite_by_php")
        },
        SessionOptionsCase {
            path: Some("/prod/"),
            session_options: php_array![
                "cookie_domain" => "",
                "cookie_secure" => true,
                "cookie_httponly" => true,
                "cookie_samesite" => "lax",
            ],
            expected: Some(("/prod/", "", true, true, "lax")),
            ..case("set_cookie_path_by_php")
        },
        SessionOptionsCase {
            secure: Some(true),
            session_options: php_array![
                "cookie_path" => "/test/",
                "cookie_domain" => "",
                "cookie_httponly" => true,
                "cookie_samesite" => "lax",
            ],
            expected: Some(("/test/", "", true, true, "lax")),
            ..case("set_cookie_secure_by_php")
        },
        SessionOptionsCase {
            secure: Some(false),
            session_options: php_array![
                "cookie_path" => "/test/",
                "cookie_httponly" => true,
                "cookie_secure" => "auto",
                "cookie_samesite" => "lax",
            ],
            expected: Some(("/test/", "", false, true, "lax")),
            ..case("set_cookiesecure_auto_by_symfony_false_by_php")
        },
        SessionOptionsCase {
            secure: Some(true),
            session_options: php_array![
                "cookie_path" => "/test/",
                "cookie_httponly" => true,
                "cookie_secure" => "auto",
                "cookie_samesite" => "lax",
            ],
            expected: Some(("/test/", "", true, true, "lax")),
            ..case("set_cookiesecure_auto_by_symfony_true_by_php")
        },
        SessionOptionsCase {
            http_only: Some(true),
            session_options: php_array![
                "cookie_path" => "/test/",
                "cookie_domain" => "",
                "cookie_secure" => true,
                "cookie_samesite" => "lax",
            ],
            expected: Some(("/test/", "", true, true, "lax")),
            ..case("set_cookie_httponly_by_php")
        },
        SessionOptionsCase {
            domain: Some("test.symfony"),
            session_options: php_array![
                "cookie_path" => "/test/",
                "cookie_httponly" => true,
                "cookie_secure" => true,
                "cookie_samesite" => "lax",
            ],
            expected: Some(("/test/", "test.symfony", true, true, "lax")),
            ..case("set_cookie_domain_by_php")
        },
        SessionOptionsCase {
            samesite: Some("strict"),
            session_options: php_array![
                "cookie_path" => "/test/",
                "cookie_httponly" => true,
                "cookie_secure" => true,
                "cookie_samesite" => "lax",
            ],
            expected: Some(("/test/", "", true, true, "lax")),
            ..case("set_samesite_by_symfony")
        },
        SessionOptionsCase {
            session_options: php_array![
                "use_cookies" => false,
                "cookie_domain" => "",
                "cookie_secure" => true,
                "cookie_httponly" => true,
                "cookie_samesite" => "lax",
            ],
            ..case("set_use_cookies_false_by_symfony")
        },
    ]
}

/// The cookie's path, domain, secure, httponly and samesite.
type CookieOptions = (String, String, bool, bool, String);

fn session_cookie_options(
    case: &SessionOptionsCase,
) -> (usize, Option<(String, String)>, Option<CookieOptions>) {
    let session = Arc::new(MockSession {
        usage_indexes: vec![0, 1],
        id: "123456",
        name: "PHPSESSID",
        started: true,
        ..MockSession::default()
    });

    if let Some(samesite) = case.samesite {
        ini_set("cookie_samesite", samesite);
    }
    session_set_cookie_params(case.path, case.domain, case.secure, case.http_only);

    let listener = SessionListener::new(
        Some(Container::new(None)),
        false,
        case.session_options.clone(),
    );

    let request = new_request();
    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    set_session(&request, &session);
    let response = new_response();
    on_kernel_response(&listener, &request, &response).unwrap();

    let cookies = cookies(&response);
    let Some(cookie) = cookies.first() else {
        return (0, None, None);
    };
    (
        cookies.len(),
        Some((
            cookie.name().to_string_lossy().into_owned(),
            cookie
                .value()
                .map_or_default(|v| v.to_string_lossy().into_owned()),
        )),
        Some((
            cookie.path().to_string_lossy().into_owned(),
            cookie
                .domain()
                .map_or_default(|d| d.to_string_lossy().into_owned()),
            cookie.is_secure(),
            cookie.is_http_only(),
            cookie.same_site().map_or_default(|s| s.as_str().to_owned()),
        )),
    )
}

#[test]
fn testSessionCookieOptions() {
    for case in provide_session_options() {
        let name = case.name;
        let (count, cookie, options) = std::thread::scope(|scope| {
            scope
                .spawn(|| session_cookie_options(&case))
                .join()
                .unwrap()
        });

        match case.expected {
            Some((path, domain, secure, http_only, samesite)) => {
                assert_eq!(1, count, "{name}");
                assert_eq!(
                    Some(("PHPSESSID".to_owned(), "123456".to_owned())),
                    cookie,
                    "{name}"
                );
                assert_eq!(
                    Some((
                        path.to_owned(),
                        domain.to_owned(),
                        secure,
                        http_only,
                        samesite.to_owned()
                    )),
                    options,
                    "{name}"
                );
            }
            None => assert_eq!(0, count, "{name}"),
        }
    }
}

#[test]
fn testPhpBridgeAlreadyStartedSession() {
    let _save_path = SavePath::set_up();
    session_start().unwrap();
    let session_id = php_session::session_id().to_string_lossy().into_owned();

    let request = new_request();
    let listener = create_listener(Arc::new(PhpBridgeSessionStorageFactory::new(
        None, None, false,
    )));

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    assert!(request.with(|r| r.has_session(false)));
    assert_eq!(session_id, get_session(&request).get_id());
}

#[test]
fn testSessionCookieWrittenNoCookieGiven() {
    let _save_path = SavePath::set_up();
    let request = new_request();
    let listener = create_listener(native_factory());

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));
    let session = get_session(&request);
    session.set("hello", Value::string("world")).unwrap();

    let response = new_response();
    on_kernel_response(&listener, &request, &response).unwrap();

    let cookies = cookies(&response);
    assert_eq!(1, cookies.len());
    let session_cookie = &cookies[0];

    assert_eq!(b"PHPSESSID", session_cookie.name().as_bytes());
    assert!(session_cookie.value().is_some_and(|v| !v.is_empty()));
    assert!(!session_cookie.is_cleared());
}

#[test]
fn testSessionCookieNotWrittenCookieGiven() {
    let _save_path = SavePath::set_up();
    let session_id = create_valid_session_id();

    assert_ne!(session_id, "");

    let request = new_request();
    request.with_mut(|r| {
        r.cookies_mut()
            .set("PHPSESSID", Value::string(session_id.as_str()))
            .unwrap();
    });

    let listener = create_listener(native_factory());

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    let session = get_session(&request);
    assert_eq!(session_id, session.get_id());
    session.set("hello", Value::string("world")).unwrap();

    let response = new_response();
    on_kernel_response(&listener, &request, &response).unwrap();
    assert_eq!(session_id, session.get_id());

    assert_eq!(0, cookies(&response).len());
}

#[test]
fn testSessionIdKeptByPhpFromAPreviousRequestIsIgnored() {
    let _save_path = SavePath::set_up();
    let previous_session_id = create_valid_session_id();

    assert_eq!(
        previous_session_id,
        php_session::session_id().to_string_lossy()
    );

    let request = new_request();
    request.with_mut(|r| {
        r.cookies_mut()
            .set("PHPSESSID", Value::string("REQUEST-SESSION-ID"))
            .unwrap();
    });

    let listener = create_listener(native_factory());

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    assert_eq!("REQUEST-SESSION-ID", get_session(&request).get_id());
}

/// The anonymous `SessionStorageFactoryInterface`: a native storage with
/// the given id.
#[derive(Debug)]
struct FixedIdStorageFactory {
    session_id: String,
}

impl SessionStorageFactoryInterface for FixedIdStorageFactory {
    fn create_storage(
        &self,
        _: Option<&RequestHandle>,
    ) -> FoundationResult<Arc<dyn SessionStorageInterface>> {
        let storage = NativeSessionStorage::new(&PhpArray::new(), None, None)?;
        storage.set_id(&self.session_id)?;

        Ok(Arc::new(storage))
    }
}

#[test]
fn testNewSessionIdIsNotOverwritten() {
    let _save_path = SavePath::set_up();
    let new_session_id = create_valid_session_id();

    assert_ne!(new_session_id, "");

    // the id comes from the storage factory below, not from the state PHP kept from a previous request
    php_session::set_session_id("");

    let request = new_request();
    request.with_mut(|r| {
        r.cookies_mut()
            .set("PHPSESSID", Value::string("OLD-SESSION-ID"))
            .unwrap();
    });

    let listener = create_listener(Arc::new(FixedIdStorageFactory {
        session_id: new_session_id.clone(),
    }));

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    let session = get_session(&request);
    assert_eq!(new_session_id, session.get_id());
    session.set("hello", Value::string("world")).unwrap();

    let response = new_response();
    on_kernel_response(&listener, &request, &response).unwrap();
    assert_eq!(new_session_id, session.get_id());

    let cookies = cookies(&response);

    assert_eq!(1, cookies.len());
    let session_cookie = &cookies[0];

    assert_eq!(b"PHPSESSID", session_cookie.name().as_bytes());
    assert_eq!(
        Some(new_session_id.as_bytes()),
        session_cookie.value().map(PhpString::as_bytes)
    );
}

#[test]
fn testSessionCookieClearedWhenInvalidated() {
    let _save_path = SavePath::set_up();
    let session_id = create_valid_session_id();
    let request = new_request();
    request.with_mut(|r| {
        r.cookies_mut()
            .set("PHPSESSID", Value::string(session_id.as_str()))
            .unwrap();
    });
    let listener = create_listener(native_factory());

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    let session = get_session(&request);
    session.start().unwrap();
    let session_id = session.get_id();
    assert_ne!(session_id, "");
    set_session_var("hello", Value::string("world")); // check compatibility to php session bridge

    session.invalidate(None).unwrap();

    let response = new_response();
    on_kernel_response(&listener, &request, &response).unwrap();

    let cookies = cookies(&response);
    assert_eq!(1, cookies.len());
    let session_cookie = &cookies[0];

    assert_eq!(b"PHPSESSID", session_cookie.name().as_bytes());
    assert!(session_cookie.is_cleared());
}

#[test]
fn testSessionCookieNotClearedWhenOtherVariablesSet() {
    let _save_path = SavePath::set_up();
    let session_id = create_valid_session_id();
    let request = new_request();
    request.with_mut(|r| {
        r.cookies_mut()
            .set("PHPSESSID", Value::string(session_id.as_str()))
            .unwrap();
    });
    let listener = create_listener(native_factory());

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    let session = get_session(&request);
    session.start().unwrap();
    let session_id = session.get_id();
    assert_ne!(session_id, "");
    set_session_var("hello", Value::string("world"));

    let response = new_response();
    on_kernel_response(&listener, &request, &response).unwrap();

    assert_eq!(0, cookies(&response).len());
}

#[test]
fn testSessionCookieSetWhenOtherNativeVariablesSet() {
    let _save_path = SavePath::set_up();
    let request = new_request();
    let listener = create_listener(native_factory());

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    let session = get_session(&request);
    session.start().unwrap();
    let session_id = session.get_id();
    assert_ne!(session_id, "");
    set_session_var("hello", Value::string("world"));

    let response = new_response();
    on_kernel_response(&listener, &request, &response).unwrap();

    let cookies = cookies(&response);
    assert_eq!(1, cookies.len());
    let session_cookie = &cookies[0];

    assert_eq!(b"PHPSESSID", session_cookie.name().as_bytes());
    assert!(session_cookie.value().is_some_and(|v| !v.is_empty()));
    assert!(!session_cookie.is_cleared());
}

/// The anonymous `AbstractSessionListener` whose `getSession()` is null.
struct NullSessionSource;

impl SessionSource for NullSessionSource {
    fn get_session(&self, _: Option<&Arc<dyn psr_container::ContainerInterface>>) -> SessionResult {
        Ok(None)
    }
}

#[test]
fn testOnlyTriggeredOnMainRequest() {
    let listener =
        AbstractSessionListener::with_source(NullSessionSource, None, false, PhpArray::new());

    let request = new_request();
    let event = request_event(&request, SUB_REQUEST);

    // sub request
    listener.on_kernel_request(&event);

    assert!(!event.is_main_request());
    assert!(!request.with(|r| r.has_session(false)));
}

#[test]
fn testSessionIsSet() {
    let session = Arc::new(MockSession {
        name: "PHPSESSID",
        ..MockSession::default()
    });
    let session_factory = MockSessionFactory::new(&session);

    let container = container(vec![
        (
            "session_factory",
            self::session_factory(session_factory.clone()),
        ),
        (
            "request_stack",
            RequestStackObject::value(RequestStack::new([])),
        ),
    ]);

    let request = new_request();
    let listener = listener(&container, false);

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    assert!(request.with(|r| r.has_session(false)));
    assert!(is_mock(&get_session(&request), &session));
    assert_eq!(1, session.calls().get_name);
    assert_eq!(1, session_factory.calls());
}

#[test]
fn testSessionUsesFactory() {
    let session = Arc::new(MockSession {
        name: "PHPSESSID",
        ..MockSession::default()
    });
    let session_factory = MockSessionFactory::new(&session);

    let container = container_with_factory(&session_factory);

    let request = new_request();
    let listener = listener(&container, false);

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    assert!(request.with(|r| r.has_session(false)));
    assert!(is_mock(&get_session(&request), &session));
    assert_eq!(1, session.calls().get_name);
    assert_eq!(1, session_factory.calls());
}

#[test]
fn testUsesFactoryWhenNeeded() {
    let session = Arc::new(MockSession {
        name: "foo",
        ..MockSession::default()
    });
    let session_factory = MockSessionFactory::new(&session);

    let container = container_with_factory(&session_factory);

    let request = new_request();
    let listener = listener(&container, false);

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    get_session(&request);

    on_kernel_response(&listener, &request, &new_response()).unwrap();

    assert_eq!(1, session.calls().get_name);
    assert_eq!(1, session_factory.calls());
}

#[test]
fn testDontUsesFactoryWhenSessionIsNotUsed() {
    let session = Arc::new(MockSession::default());
    let session_factory = MockSessionFactory::new(&session);

    let container = container_with_factory(&session_factory);

    let request = new_request();
    let listener = listener(&container, false);

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    on_kernel_response(&listener, &request, &new_response()).unwrap();

    assert_eq!(0, session_factory.calls());
}

#[test]
fn testResponseIsPrivateIfSessionStarted() {
    let session = Arc::new(MockSession {
        usage_indexes: vec![1],
        name: "foo",
        ..MockSession::default()
    });
    let session_factory = MockSessionFactory::new(&session);

    let container = container_with_factory(&session_factory);

    let listener = listener(&container, false);

    let request = new_request();
    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    get_session(&request);

    let response = new_response();
    on_kernel_response(&listener, &request, &response).unwrap();

    assert!(has_header(&response, "Expires"));
    assert!(has_directive(&response, "private"));
    assert!(has_directive(&response, "must-revalidate"));
    assert_eq!(Value::string("0"), directive(&response, "max-age"));
    assert!(expires_is_not_after_now(&response));
    assert!(!has_header(&response, NO_AUTO_CACHE_CONTROL_HEADER));
    assert_eq!(1, session.calls().get_usage_index);
    assert_eq!(1, session.calls().get_name);
    assert_eq!(1, session_factory.calls());
}

#[test]
fn testResponseIsStillPublicIfSessionStartedAndHeaderPresent() {
    let session = Arc::new(MockSession {
        usage_indexes: vec![1],
        ..MockSession::default()
    });

    let container = container(Vec::new());

    let listener = listener(&container, false);

    let request = new_request();
    set_session(&request, &session);
    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    let response = new_response();
    response.with_mut(|r| {
        r.cache_control("CDN").unwrap().set_max_age(3600).unwrap();
    });
    set_no_auto_cache_control(&response);

    on_kernel_response(&listener, &request, &response).unwrap();

    assert!(has_directive(&response, "public"));
    assert!(!has_header(&response, "Expires"));
    assert!(!has_directive(&response, "private"));
    assert!(!has_directive(&response, "must-revalidate"));
    assert_eq!(Value::string("60"), directive(&response, "s-maxage"));
    assert_eq!(
        Some("max-age=3600".to_owned()),
        header(&response, "CDN-Cache-Control")
    );
    assert!(!has_header(&response, NO_AUTO_CACHE_CONTROL_HEADER));
    assert_eq!(1, session.calls().get_usage_index);
}

#[test]
fn testSessionSaveAndResponseHasSessionCookie() {
    let session = Arc::new(MockSession {
        usage_indexes: vec![0],
        id: "123456",
        name: "PHPSESSID",
        started: true,
        ..MockSession::default()
    });

    let container = container(Vec::new());

    let listener = listener(&container, false);

    let request = new_request();
    set_session(&request, &session);
    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    let response = new_response();
    on_kernel_response(&listener, &request, &response).unwrap();

    let cookies = cookies(&response);
    assert_eq!(1, cookies.len());
    assert_eq!(b"PHPSESSID", cookies[0].name().as_bytes());
    assert_eq!(
        Some(&b"123456"[..]),
        cookies[0].value().map(PhpString::as_bytes)
    );
    assert_eq!(
        Calls {
            get_usage_index: 1,
            get_id: 1,
            get_name: 1,
            save: 1,
        },
        session.calls()
    );
}

#[test]
fn testUninitializedSessionUsingSessionFromRequest() {
    let response = new_response();
    set_no_auto_cache_control(&response);

    let request = new_request();
    let storage = NativeSessionStorage::new(&PhpArray::new(), None, None).unwrap();
    let session: Arc<dyn SessionInterface> =
        Arc::new(Session::new(Arc::new(storage), None, None, None).unwrap());
    request.with_mut(|r| r.set_session(session));

    let listener = listener(&container(Vec::new()), false);
    on_kernel_response(&listener, &request, &response).unwrap();
    assert!(!has_header(&response, "Expires"));
    assert!(has_directive(&response, "public"));
    assert!(!has_directive(&response, "private"));
    assert!(!has_directive(&response, "must-revalidate"));
    assert_eq!(Value::string("60"), directive(&response, "s-maxage"));
    assert!(!has_header(&response, NO_AUTO_CACHE_CONTROL_HEADER));
}

#[test]
fn testUninitializedSessionWithoutInitializedSession() {
    let response = new_response();
    set_no_auto_cache_control(&response);

    let container: Arc<dyn psr_container::ContainerInterface> =
        Arc::new(ServiceLocator::new(Vec::new()));

    let listener = SessionListener::new(Some(container), false, PhpArray::new());
    on_kernel_response(&listener, &new_request(), &response).unwrap();
    assert!(!has_header(&response, "Expires"));
    assert!(has_directive(&response, "public"));
    assert!(!has_directive(&response, "private"));
    assert!(!has_directive(&response, "must-revalidate"));
    assert_eq!(Value::string("60"), directive(&response, "s-maxage"));
}

#[test]
fn testResponseHeadersMaxAgeAndExpiresNotBeOverriddenIfSessionStarted() {
    let session = Arc::new(MockSession {
        usage_indexes: vec![1],
        name: "foo",
        ..MockSession::default()
    });
    let session_factory = MockSessionFactory::new(&session);

    let container = container_with_factory(&session_factory);

    let listener = listener(&container, false);

    let request = new_request();
    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    get_session(&request);

    let response = new_response();
    response.with_mut(|r| {
        r.set_private().unwrap();
        r.set_max_age(600).unwrap();
    });
    on_kernel_response(&listener, &request, &response).unwrap();

    assert!(has_header(&response, "expires"));
    assert!((clock::time() + 600 - expires(&response)).abs() <= 1);
    assert!(!has_header(&response, "max-age"));
    assert_eq!(Value::string("600"), directive(&response, "max-age"));
    assert!(!has_directive(&response, "public"));
    assert!(has_directive(&response, "private"));
    assert!(has_directive(&response, "must-revalidate"));
    assert!(!has_header(&response, NO_AUTO_CACHE_CONTROL_HEADER));
    assert_eq!(1, session.calls().get_usage_index);
    assert_eq!(1, session.calls().get_name);
    assert_eq!(1, session_factory.calls());
}

#[test]
fn testResponseHeadersMaxAgeAndExpiresDefaultValuesIfSessionStarted() {
    let session = Arc::new(MockSession {
        usage_indexes: vec![1],
        ..MockSession::default()
    });

    let container = container(Vec::new());

    let listener = listener(&container, false);

    let request = new_request();
    set_session(&request, &session);
    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    let response = new_response();
    on_kernel_response(&listener, &request, &response).unwrap();

    assert!(has_header(&response, "expires"));
    assert!((clock::time() - expires(&response)).abs() <= 1);
    assert!(!has_header(&response, "max-age"));
    assert_eq!(Value::string("0"), directive(&response, "max-age"));
    assert!(!has_directive(&response, "public"));
    assert!(has_directive(&response, "private"));
    assert!(has_directive(&response, "must-revalidate"));
    assert!(!has_header(&response, NO_AUTO_CACHE_CONTROL_HEADER));
    assert_eq!(1, session.calls().get_usage_index);
}

/// `$response->getExpires()->getTimestamp()`.
fn expires(response: &ResponseHandle) -> i64 {
    response.with(|r| r.get_expires().unwrap().unwrap().timestamp())
}

/// PHP sets the default time zone to `America/Los_Angeles`; the port makes
/// the date from the timestamp and never reads a local time.
#[test]
fn testResponseExpiresIsComputedFromNowIfSessionStarted() {
    let _clock = clock::mock(1_234_567_890);

    let session = Arc::new(MockSession {
        usage_indexes: vec![1],
        ..MockSession::default()
    });
    let listener = listener(&container(Vec::new()), false);

    let request = new_request();
    set_session(&request, &session);
    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    let response = new_response();
    response.with_mut(|r| {
        r.set_private().unwrap();
        r.set_max_age(600).unwrap();
    });
    on_kernel_response(&listener, &request, &response).unwrap();

    assert_eq!(
        Some("Fri, 13 Feb 2009 23:41:30 GMT".to_owned()),
        header(&response, "Expires")
    );
}

#[test]
fn testResponseHeadersExpiresDuringTheRepeatedHourOfADaylightSavingTimeChange() {
    // 2026-11-01 01:38:00 PST, the second 01:38:00 of that day
    let _clock = clock::mock(1_793_525_880);

    let session = Arc::new(MockSession {
        usage_indexes: vec![1],
        ..MockSession::default()
    });
    let listener = listener(&container(Vec::new()), false);

    let request = new_request();
    set_session(&request, &session);
    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));

    let response = new_response();
    response
        .with_mut(|r| r.set_max_age(600).map(|_| ()))
        .unwrap();
    on_kernel_response(&listener, &request, &response).unwrap();

    assert_eq!(
        Some("Sun, 01 Nov 2026 09:48:00 GMT".to_owned()),
        header(&response, "expires")
    );
    assert_eq!(1, session.calls().get_usage_index);
}

#[test]
fn testPrivateResponseMaxAgeIsRespectedIfSessionStarted() {
    let session = Arc::new(MockSession {
        usage_indexes: vec![1],
        ..MockSession::default()
    });
    let request = request_with_server(php_array!["SERVER_PROTOCOL" => "HTTP/1.0"]);
    set_session(&request, &session);

    let response = new_response();
    response.with_mut(|r| {
        r.headers_mut()
            .set(b"Cache-Control", "no-cache", true)
            .unwrap();
        request.with_mut(|q| r.prepare(q).map(|_| ())).unwrap();
    });

    let listener = listener(&container(Vec::new()), false);
    on_kernel_response(&listener, &request, &response).unwrap();

    assert_eq!(Some(0), response.with(Response::get_max_age).unwrap());
    assert!(!has_directive(&response, "public"));
    assert!(has_directive(&response, "private"));
    assert!(has_directive(&response, "must-revalidate"));
    assert!(expires_is_not_after_now(&response));
    assert!(!has_header(&response, NO_AUTO_CACHE_CONTROL_HEADER));
    assert_eq!(1, session.calls().get_usage_index);
}

#[test]
fn testTargetedCacheControlIsPrivateIfSessionStarted() {
    const PRIVATE: &str = "max-age=0, must-revalidate, private";
    let session = Arc::new(MockSession {
        usage_indexes: vec![1],
        ..MockSession::default()
    });
    let listener = listener(&container(Vec::new()), false);

    let request = new_request();
    set_session(&request, &session);

    let response = new_response();
    response.with_mut(|r| {
        r.set_public().unwrap();
        r.set_max_age(300).unwrap();
        r.cache_control("CDN")
            .unwrap()
            .set_max_age(3600)
            .unwrap()
            .set_stale_if_error(86400)
            .unwrap();
        r.headers_mut()
            .set(b"Cloudflare-CDN-Cache-Control", "max-age=7200", true)
            .unwrap();
    });
    on_kernel_response(&listener, &request, &response).unwrap();

    assert_eq!(Some(PRIVATE.to_owned()), header(&response, "Cache-Control"));
    assert_eq!(
        Some(PRIVATE.to_owned()),
        header(&response, "CDN-Cache-Control")
    );
    let headers = response.with(|r| r.headers().all_preserve_case());
    let values = headers
        .iter()
        .filter(|(name, _)| name.bytes().as_ref() == b"Cloudflare-CDN-Cache-Control");
    assert_eq!(1, values.count());
    assert_eq!(1, session.calls().get_usage_index);
    assert_eq!(
        Some(PRIVATE.to_owned()),
        header(&response, "Cloudflare-CDN-Cache-Control")
    );
}

#[test]
fn testSurrogateMainRequestIsPublic() {
    let session = Arc::new(MockSession {
        usage_indexes: vec![0, 1],
        name: "PHPSESSID",
        ..MockSession::default()
    });
    let session_factory = MockSessionFactory::new(&session);

    let container = container_with_factory(&session_factory);

    let listener = listener(&container, false);

    let request = new_request();
    let response = new_response();
    response.with_mut(|r| {
        r.set_cache(&php_array!["public" => true, "max_age" => "30"])
            .map(|_| ())
            .unwrap();
    });
    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));
    assert!(request.with(|r| r.has_session(false)));

    let sub_request = Handle::new(request.with(Clone::clone));
    assert!(same_session(
        &get_session(&request),
        &get_session(&sub_request)
    ));
    listener.on_kernel_request(&request_event(&sub_request, MAIN_REQUEST));
    on_kernel_response(&listener, &sub_request, &response).unwrap();

    assert!(!has_header(&response, "Expires"));
    assert!(!has_directive(&response, "private"));
    assert!(!has_directive(&response, "must-revalidate"));
    assert_eq!(Value::string("30"), directive(&response, "max-age"));

    on_kernel_response(&listener, &request, &response).unwrap();

    assert!(has_directive(&response, "private"));
    assert!(has_directive(&response, "must-revalidate"));
    assert_eq!(Value::string("0"), directive(&response, "max-age"));

    assert!(has_header(&response, "Expires"));
    assert!(expires_is_not_after_now(&response));
    assert_eq!(1, session.calls().get_name);
    assert_eq!(2, session.calls().get_usage_index);
    assert_eq!(1, session_factory.calls());
}

#[test]
fn testGetSessionIsCalledOnce() {
    let session = Arc::new(MockSession {
        name: "PHPSESSID",
        ..MockSession::default()
    });
    let session_factory = MockSessionFactory::new(&session);

    let request_stack = RequestStack::new([]);
    let main_request = request_with_server(php_array!["HTTPS" => "on"]);
    request_stack.push(main_request.clone());

    let container = container(vec![
        (
            "session_factory",
            self::session_factory(session_factory.clone()),
        ),
        ("request_stack", RequestStackObject::value(request_stack)),
    ]);

    let event = request_event(&main_request, MAIN_REQUEST);

    let listener = listener(&container, false);
    listener.on_kernel_request(&event);

    // storage->setOptions() should have been called already
    let sub_request = Handle::new(
        main_request
            .with_mut(|r| r.duplicate(Duplicate::default()))
            .unwrap(),
    );
    // at this point both main and subrequest have a closure to build the session

    get_session(&main_request);

    // calling the factory on the subRequest should not trigger a second call to storage->setOptions()
    get_session(&sub_request);

    assert_eq!(1, session.calls().get_name);
    assert_eq!(1, session_factory.calls());
}

#[test]
fn testGetSessionSetsSessionOnMainRequest() {
    let _save_path = SavePath::set_up();
    let main_request = new_request();
    let listener = create_listener(native_factory());

    listener.on_kernel_request(&request_event(&main_request, MAIN_REQUEST));

    assert!(!main_request.with(|r| r.has_session(true)));

    let sub_request = Handle::new(
        main_request
            .with_mut(|r| r.duplicate(Duplicate::default()))
            .unwrap(),
    );

    listener.on_kernel_request(&request_event(&sub_request, SUB_REQUEST));

    let session = get_session(&sub_request);

    assert!(main_request.with(|r| r.has_session(true)));
    assert!(same_session(&session, &get_session(&main_request)));
}

/// A request whose `_stateless` attribute is true.
fn stateless_request() -> RequestHandle {
    let request = new_request();
    request.with_mut(|r| r.attributes_mut().set("_stateless", Value::Bool(true)));
    request
}

#[test]
fn testSessionUsageExceptionIfStatelessAndSessionUsed() {
    let session = Arc::new(MockSession {
        usage_indexes: vec![1],
        name: "foo",
        ..MockSession::default()
    });
    let session_factory = MockSessionFactory::new(&session);

    let container = container_with_factory(&session_factory);

    let listener = listener(&container, true);

    let request = stateless_request();
    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));
    get_session(&request);

    let error = on_kernel_response(&listener, &request, &new_response()).unwrap_err();
    assert!(instance_of(&*error, UNEXPECTED_SESSION_USAGE));
    assert_eq!(1, session.calls().get_usage_index);
    assert_eq!(1, session.calls().get_name);
    assert_eq!(1, session_factory.calls());
}

#[test]
fn testSessionUsageLogIfStatelessAndSessionUsed() {
    let session = Arc::new(MockSession {
        usage_indexes: vec![1],
        name: "foo",
        ..MockSession::default()
    });
    let session_factory = MockSessionFactory::new(&session);

    let logger = MockObject::new("MockObject_LoggerInterface");

    let container = container(vec![
        (
            "session_factory",
            self::session_factory(session_factory.clone()),
        ),
        ("logger", Value::Object(logger.clone())),
    ]);

    let listener = listener(&container, false);

    let request = stateless_request();
    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));
    get_session(&request);

    on_kernel_response(&listener, &request, &new_response()).unwrap();

    assert_eq!(1, logger.calls("warning"));
    assert_eq!(1, session.calls().get_name);
    assert_eq!(1, session.calls().get_usage_index);
    assert_eq!(1, session_factory.calls());
}

#[test]
fn testSessionIsSavedWhenUnexpectedSessionExceptionThrown() {
    let session = Arc::new(MockSession {
        usage_indexes: vec![1],
        id: "123456",
        name: "PHPSESSID",
        started: true,
        ..MockSession::default()
    });
    let session_factory = MockSessionFactory::new(&session);

    let container = container_with_factory(&session_factory);

    let listener = listener(&container, true);

    let request = stateless_request();

    listener.on_kernel_request(&request_event(&request, MAIN_REQUEST));
    get_session(&request);

    let response = new_response();
    let error = on_kernel_response(&listener, &request, &response).unwrap_err();
    assert!(instance_of(&*error, UNEXPECTED_SESSION_USAGE));
    assert_eq!(
        Calls {
            get_usage_index: 1,
            get_id: 1,
            get_name: 1,
            save: 1,
        },
        session.calls()
    );
    assert_eq!(1, session_factory.calls());
}

#[test]
fn testSessionUsageCallbackWhenDebugAndStateless() {
    let session = Arc::new(MockSession {
        started: true,
        ..MockSession::default()
    });

    let request_stack = RequestStack::new([]);

    let request = stateless_request();

    request_stack.push(new_request());
    request_stack.push(request);
    let sub_request = new_request();
    request_stack.push(sub_request.clone());
    set_session(&sub_request, &session);

    let collected = Arc::new(AtomicUsize::new(0));
    let collector = {
        let collected = Arc::clone(&collected);
        Closure::object(move |_| {
            collected.fetch_add(1, Ordering::Relaxed);
            Ok(Value::Null)
        })
    };

    let container = container(vec![
        ("request_stack", RequestStackObject::value(request_stack)),
        ("session_collector", collector),
    ]);

    let error = listener(&container, true).on_session_usage().unwrap_err();
    assert!(instance_of(&*error, UNEXPECTED_SESSION_USAGE));
    assert_eq!(1, collected.load(Ordering::Relaxed));
    assert_eq!(1, session.calls().save);
}

#[test]
fn testSessionUsageCallbackWhenNoDebug() {
    let session = Arc::new(MockSession {
        started: true,
        ..MockSession::default()
    });

    let request = stateless_request();

    let request_stack = RequestStack::new([]);
    request_stack.push(request);

    let collector = MockObject::new("MockObject_RequestDataCollector");

    let container = container(vec![
        ("request_stack", RequestStackObject::value(request_stack)),
        ("session_collector", Value::Object(collector.clone())),
    ]);

    listener(&container, false).on_session_usage().unwrap();
    assert_eq!(0, collector.calls("collectSessionUsage"));
    assert_eq!(0, session.calls().save);
}

#[test]
fn testSessionUsageCallbackWhenNoStateless() {
    let session = Arc::new(MockSession {
        started: true,
        ..MockSession::default()
    });

    let request_stack = RequestStack::new([]);
    request_stack.push(new_request());
    request_stack.push(new_request());

    let container = container(vec![(
        "request_stack",
        RequestStackObject::value(request_stack),
    )]);

    listener(&container, true).on_session_usage().unwrap();
    assert_eq!(0, session.calls().save);
}

#[test]
fn testReset() {
    let _save_path = SavePath::set_up();
    session_start().unwrap();
    set_session_var("test", Value::Array(php_array![0 => "test"]));
    session_write_close().unwrap();

    assert!(session_var().is_some_and(|v| v.is_truthy()));
    assert!(!php_session::session_id().is_empty());

    let container = container(Vec::new());

    listener(&container, true).reset().unwrap();

    assert_eq!(Some(Value::Array(PhpArray::new())), session_var());
    assert!(php_session::session_id().is_empty());
    assert_eq!(Status::None, php_session::session_status());
}

#[test]
fn testResetUnclosedSession() {
    let _save_path = SavePath::set_up();
    session_start().unwrap();
    set_session_var("test", Value::Array(php_array![0 => "test"]));

    assert!(session_var().is_some_and(|v| v.is_truthy()));
    assert!(!php_session::session_id().is_empty());
    assert_eq!(Status::Active, php_session::session_status());

    let container = container(Vec::new());

    listener(&container, true).reset().unwrap();

    assert_eq!(Some(Value::Array(PhpArray::new())), session_var());
    assert!(php_session::session_id().is_empty());
    assert_eq!(Status::None, php_session::session_status());
}
