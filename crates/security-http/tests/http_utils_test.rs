//! Port of `Tests/HttpUtilsTest.php`.
//!
//! The PHPUnit mocks of `UrlGeneratorInterface`, `UrlMatcherInterface`
//! and `RequestMatcherInterface` are [`StubGenerator`] and
//! [`StubMatcher`]. The stringable user of
//! `testGenerateUriIgnoresAttributesThatCannotBeRouteParameters` is
//! [`StringableUser`].
//!
//! Upstream: symfony/security-http Tests/HttpUtilsTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value, php_array};
use php2rs_rustfony_security_http::http_utils::{
    HttpUtils, RouterInterface, UrlGenerator, UrlMatcher,
};
use php2rs_rustfony_security_http::security_request_attributes::SecurityRequestAttributes;
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_http_foundation::php::with_globals;
use symfony_http_foundation::request::{Content, ContentValue, Create, Parameters, Request};
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use symfony_http_kernel::exception::{Throwable, instance_of, message_of};
use symfony_routing::exception::{Class as RoutingClass, Error as RoutingError};
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::{Arguments, Route};
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::{
    ConfigurableRequirementsInterface, ReferenceType, UrlGenerator as RoutingUrlGenerator,
    UrlGeneratorInterface,
};

/// `createStub(UrlGeneratorInterface::class)`: `generate()` returns the
/// URL; with `expected`, the one call it must get.
pub(crate) struct StubGenerator {
    url: &'static str,
    expected: Option<(&'static str, PhpArray, ReferenceType)>,
    calls: AtomicUsize,
}

impl StubGenerator {
    /// `generate()` must get this name, these parameters and this type.
    pub(crate) fn expecting(
        url: &'static str,
        expected: (&'static str, PhpArray, ReferenceType),
    ) -> Self {
        Self {
            url,
            expected: Some(expected),
            calls: AtomicUsize::new(0),
        }
    }

    /// How many times `generate()` was called.
    pub(crate) fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl UrlGenerator for StubGenerator {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some((expected_name, expected_parameters, expected_type)) = &self.expected {
            assert_eq!(expected_name.as_bytes(), name);
            assert_eq!(expected_parameters, &parameters);
            assert_eq!(*expected_type, reference_type);
        }
        Ok(PhpString::from(self.url))
    }

    /// `getContext()` returns `new RequestContext()`.
    fn context_base_url(&self) -> PhpString {
        RequestContext::default().base_url().clone()
    }

    fn set_context_base_url(&self, _base_url: &[u8]) {}
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "HttpUtils::new() takes optional collaborators"
)]
pub(crate) fn get_url_generator(generated_url: &'static str) -> Option<Arc<dyn UrlGenerator>> {
    Some(Arc::new(StubGenerator {
        url: generated_url,
        expected: None,
        calls: AtomicUsize::new(0),
    }))
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "HttpUtils::new() takes optional collaborators"
)]
fn generator(routes: RouteCollection, request: &mut Request) -> Option<Arc<dyn UrlGenerator>> {
    let mut context = RequestContext::default();
    context.from_request(request).unwrap();
    Some(Arc::new(Mutex::new(RoutingUrlGenerator::new(
        routes, context, None, None,
    ))))
}

/// `getRouter($routes, $request)`: a `RouterInterface`, or a `Router` whose
/// `getGenerator()` is the generator.
struct StubRouter {
    generator: Mutex<RoutingUrlGenerator>,
    routes: RouteCollection,
    /// `$router instanceof Router`.
    configurable: bool,
}

impl UrlGenerator for StubRouter {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        UrlGenerator::generate(&self.generator, name, parameters, reference_type)
    }

    fn context_base_url(&self) -> PhpString {
        self.generator.context_base_url()
    }

    fn set_context_base_url(&self, base_url: &[u8]) {
        self.generator.set_context_base_url(base_url);
    }

    fn as_router(&self) -> Option<&dyn RouterInterface> {
        Some(self)
    }
}

impl RouterInterface for StubRouter {
    fn generate_strictly(
        &self,
        name: &[u8],
        parameters: PhpArray,
    ) -> Result<PhpString, RoutingError> {
        let mut generator = self.generator.lock().unwrap();
        let strict = generator.is_strict_requirements();
        if self.configurable {
            generator.set_strict_requirements(Some(true));
        }
        let url = UrlGeneratorInterface::generate(
            &*generator,
            name,
            parameters,
            ReferenceType::AbsolutePath,
        );
        generator.set_strict_requirements(strict);
        url
    }

    fn context_parameter(&self, name: &[u8]) -> Option<Value> {
        self.generator
            .lock()
            .unwrap()
            .context()
            .parameter(name)
            .cloned()
    }

    fn with_route_collection(
        &self,
        read: &mut dyn FnMut(&RouteCollection),
    ) -> Result<(), Throwable> {
        read(&self.routes);
        Ok(())
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "HttpUtils::new() takes optional collaborators"
)]
fn router(routes: RouteCollection, request: &mut Request) -> Option<Arc<dyn UrlGenerator>> {
    let mut context = RequestContext::default();
    context.from_request(request).unwrap();
    Some(Arc::new(StubRouter {
        generator: Mutex::new(RoutingUrlGenerator::new(
            routes.clone(),
            context,
            None,
            None,
        )),
        routes,
        configurable: false,
    }))
}

/// What a stubbed matcher method does.
enum Answer {
    Returns(PhpArray),
    Throws(fn() -> Throwable),
}

/// `createMock(UrlMatcherInterface::class)` (`request: false`) or
/// `createMock(RequestMatcherInterface::class)` (`request: true`).
struct StubMatcher {
    request: bool,
    answer: Answer,
    paths: Mutex<Vec<PhpString>>,
    calls: AtomicUsize,
}

impl StubMatcher {
    fn new(request: bool, answer: Answer) -> Arc<Self> {
        Arc::new(Self {
            request,
            answer,
            paths: Mutex::default(),
            calls: AtomicUsize::new(0),
        })
    }

    fn answer(&self) -> Result<PhpArray, Throwable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        match &self.answer {
            Answer::Returns(parameters) => Ok(parameters.clone()),
            Answer::Throws(error) => Err(error()),
        }
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl UrlMatcher for StubMatcher {
    fn context_scheme(&self) -> PhpString {
        PhpString::from("http")
    }

    fn match_request(&self, _request: &mut Request) -> Option<Result<PhpArray, Throwable>> {
        self.request.then(|| self.answer())
    }

    fn match_path(&self, pathinfo: &[u8]) -> Result<PhpArray, Throwable> {
        assert!(!self.request, "a RequestMatcherInterface has no match()");
        self.paths.lock().unwrap().push(PhpString::from(pathinfo));
        self.answer()
    }
}

/// `createStub(UrlMatcherInterface::class)` with the context
/// `new RequestContext('', 'GET', 'localhost', 'https')`.
struct SecureMatcher;

impl UrlMatcher for SecureMatcher {
    fn context_scheme(&self) -> PhpString {
        PhpString::from("https")
    }

    fn match_request(&self, _request: &mut Request) -> Option<Result<PhpArray, Throwable>> {
        None
    }

    fn match_path(&self, _pathinfo: &[u8]) -> Result<PhpArray, Throwable> {
        Ok(PhpArray::new())
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "HttpUtils::new() takes optional collaborators"
)]
fn matcher(matcher: &Arc<StubMatcher>) -> Option<Arc<dyn UrlMatcher>> {
    Some(matcher.clone())
}

/// `localhost`, `example.com` and its subdomains.
const SUBDOMAINS: &str = "{^https?://(?:%s|(?:.+\\.)?example\\.com)$}i";

fn get_request(path: &str) -> Request {
    Request::create_with(
        path,
        Create {
            method: Some(PhpString::from("get")),
            ..Create::default()
        },
    )
    .unwrap()
}

fn utils(generator: Option<Arc<dyn UrlGenerator>>, domain_regexp: Option<&str>) -> HttpUtils {
    HttpUtils::new(generator, None, domain_regexp, None)
}

fn is_redirect(
    utils: &HttpUtils,
    path: &str,
    expected: &str,
) -> symfony_http_foundation::redirect_response::RedirectResponse {
    let response = utils
        .create_redirect_response(&mut get_request("/"), path.as_bytes(), 302)
        .unwrap();
    assert!(
        response.is_redirect(Some(expected.as_bytes())),
        "{:?}",
        response.get_target_url()
    );
    response
}

#[test]
fn testCreateRedirectResponseWithPath() {
    let utils = utils(get_url_generator("/foo/bar"), None);
    let response = is_redirect(&utils, "/foobar", "http://localhost/foobar");

    assert_eq!(302, response.get_status_code());
}

#[test]
fn testCreateRedirectResponseWithAbsoluteUrl() {
    let utils = utils(get_url_generator("/foo/bar"), None);
    is_redirect(&utils, "http://symfony.com/", "http://symfony.com/");
}

#[test]
fn testCreateRedirectResponseWithDomainRegexp() {
    let utils = utils(
        get_url_generator("/foo/bar"),
        Some("#^https?://symfony\\.com$#i"),
    );
    is_redirect(&utils, "http://symfony.com/blog", "http://symfony.com/blog");
}

#[test]
fn testCreateRedirectResponseWithRequestsDomain() {
    let utils = utils(get_url_generator("/foo/bar"), Some("#^https?://%s$#i"));
    is_redirect(&utils, "http://localhost/blog", "http://localhost/blog");
}

#[rstest]
#[case::foobar(None, "/foobar", "http://localhost/foobar")]
#[case::without_domain_regex(None, "http://symfony.com/", "http://symfony.com/")]
#[case::symfony_regex(
    Some("#^https?://symfony\\.com$#i"),
    "http://symfony.com/blog",
    "http://symfony.com/blog"
)]
#[case::request_domain_regex(
    Some("#^https?://%s$#i"),
    "http://localhost/blog",
    "http://localhost/blog"
)]
#[case::request_domain_with_a_query_string(
    Some("#^https?://%s$#i"),
    "http://localhost?foo",
    "http://localhost?foo"
)]
#[case::subdomain(
    Some(SUBDOMAINS),
    "https://www.example.com/foo?bar=.pirate.net#baz",
    "https://www.example.com/foo?bar=.pirate.net#baz"
)]
#[case::subdomain_followed_by_a_query_string(
    Some(SUBDOMAINS),
    "https://www.example.com?foo=.pirate.net",
    "https://www.example.com?foo=.pirate.net"
)]
#[case::subdomain_followed_by_a_fragment(
    Some(SUBDOMAINS),
    "https://www.example.com#.pirate.net",
    "https://www.example.com#.pirate.net"
)]
#[case::custom_scheme(
    None,
    "android-app://com.google.android.gm/",
    "android-app://com.google.android.gm/"
)]
#[case::custom_scheme_with_all_url_components(
    None,
    "android-app://foo:bar@www.example.com:8080/software/index.html?lite=true#section1",
    "android-app://foo:bar@www.example.com:8080/software/index.html?lite=true#section1"
)]
fn testCreateRedirectResponse(
    #[case] domain_regexp: Option<&str>,
    #[case] path: &str,
    #[case] expected_redirect_uri: &str,
) {
    let utils = utils(get_url_generator("/foo/bar"), domain_regexp);
    let response = is_redirect(&utils, path, expected_redirect_uri);

    assert_eq!(302, response.get_status_code());
}

#[rstest]
#[case::pirate("http://pirate.net/foo")]
#[case::backslashes("http:\\\\pirate.net/foo")]
#[case::slash_backslash("http:/\\pirate.net/foo")]
#[case::backslash_slash("http:\\/pirate.net/foo")]
#[case::many_slashes("http://////pirate.net/foo")]
#[case::no_host("http:///foo")]
fn testCreateRedirectResponseWithBadRequestsDomain(#[case] url: &str) {
    let utils = utils(get_url_generator("/foo/bar"), Some("#^https?://%s$#i"));
    is_redirect(&utils, url, "http://localhost/");
}

/// `badRequestSubDomainUrls()`.
#[rstest]
#[case::path("https://pirate.net/foo")]
#[case::path_dot("https://pirate.net/.example.com")]
#[case::query("https://pirate.net?.example.com")]
#[case::fragment("https://pirate.net#.example.com")]
#[case::backslash("https://pirate.net\\.example.com")]
#[case::query_value("https://pirate.net?foo=.example.com")]
#[case::backslash_user("https://pirate.net\\@www.example.com")]
#[case::user("https://www.example.com@pirate.net")]
#[case::backslash_password("https://www.example.com\\@pirate.net")]
#[case::query_user("https://?@pirate.net")]
fn testCreateRedirectResponseWithBadRequestsSubDomain(#[case] url: &str) {
    let utils = utils(get_url_generator("/foo/bar"), Some(SUBDOMAINS));
    is_redirect(&utils, url, "http://localhost/");
}

/// `badRequestSubDomainUrls()`, with a matcher whose context is
/// `new RequestContext('', 'GET', 'localhost', 'https')`.
#[rstest]
#[case::path("https://pirate.net/foo")]
#[case::path_dot("https://pirate.net/.example.com")]
#[case::query("https://pirate.net?.example.com")]
#[case::fragment("https://pirate.net#.example.com")]
#[case::backslash("https://pirate.net\\.example.com")]
#[case::query_value("https://pirate.net?foo=.example.com")]
#[case::backslash_user("https://pirate.net\\@www.example.com")]
#[case::user("https://www.example.com@pirate.net")]
#[case::backslash_password("https://www.example.com\\@pirate.net")]
#[case::query_user("https://?@pirate.net")]
fn testCreateRedirectResponseWithBadSecureRequestsSubDomain(#[case] url: &str) {
    let utils = HttpUtils::new(
        get_url_generator("/foo/bar"),
        Some(Arc::new(SecureMatcher)),
        None,
        Some("{^https://(?:%s|(?:.+\\.)?example\\.com)$}i"),
    );
    is_redirect(&utils, url, "http://localhost/");
}

#[test]
fn testCreateRedirectResponseWithProtocolRelativeTarget() {
    let utils = utils(get_url_generator("/foo/bar"), Some("#^https?://%s$#i"));
    // Protocol-relative redirection should not be supported for security reasons
    is_redirect(
        &utils,
        "//evil.com/do-bad-things",
        "http://localhost//evil.com/do-bad-things",
    );
}

#[test]
fn testCreateRedirectResponseWithRouteName() {
    let url_generator = Arc::new(StubGenerator {
        url: "http://localhost/foo/bar",
        expected: Some(("foobar", PhpArray::new(), ReferenceType::AbsoluteUrl)),
        calls: AtomicUsize::new(0),
    });
    let utils = utils(Some(url_generator.clone()), None);

    is_redirect(&utils, "foobar", "http://localhost/foo/bar");
    assert_eq!(1, url_generator.calls.load(Ordering::SeqCst));
}

#[test]
fn testCreateRequestWithPath() {
    let mut request = get_request("/");
    request.server_mut().set("Foo", Value::from("bar"));

    let utils = utils(get_url_generator("/foo/bar"), None);
    let mut sub_request = utils.create_request(&mut request, b"/foobar").unwrap();

    assert_eq!("GET", sub_request.get_method().unwrap().to_string_lossy());
    assert_eq!(
        "/foobar",
        sub_request.get_path_info().unwrap().to_string_lossy()
    );
    assert_eq!(
        Value::from("bar"),
        sub_request.server().get("Foo", Value::Null)
    );
}

#[test]
fn testCreateRequestWithRouteName() {
    let url_generator = Arc::new(StubGenerator {
        url: "/foo/bar",
        expected: None,
        calls: AtomicUsize::new(0),
    });
    let utils = utils(Some(url_generator.clone()), None);

    let mut sub_request = utils
        .create_request(&mut get_request("/"), b"foobar")
        .unwrap();

    assert_eq!(
        "/foo/bar",
        sub_request.get_path_info().unwrap().to_string_lossy()
    );
    assert_eq!(1, url_generator.calls.load(Ordering::SeqCst));
}

#[test]
fn testCreateRequestWithAbsoluteUrl() {
    let utils = utils(get_url_generator("/foo/bar"), None);
    let mut sub_request = utils
        .create_request(&mut get_request("/"), b"http://symfony.com/")
        .unwrap();

    assert_eq!("/", sub_request.get_path_info().unwrap().to_string_lossy());
}

#[test]
fn testCreateRequestDoesNotReadTheBodyOfTheMainRequest() {
    let mut request = Request::create_with(
        "/",
        Create {
            method: Some("POST".into()),
            server: php_array!["CONTENT_TYPE" => "application/json"],
            content: Content::String("{\"foo\":\"bar\"}".into()),
            ..Create::default()
        },
    )
    .unwrap();

    let utils = utils(get_url_generator("/foo/bar"), None);
    let mut sub_request = utils.create_request(&mut request, b"/foobar").unwrap();

    // a null content would be read from php://input, which holds the body
    // of the main request
    with_globals(|globals| globals.input = b"{\"foo\":\"bar\"}".as_slice().into());
    let content = sub_request.get_content(false).unwrap();
    assert!(matches!(content, ContentValue::String(content) if content.as_bytes().is_empty()));
}

#[test]
fn testCreateRequestPassesSessionToTheNewRequest() {
    let mut request = get_request("/");
    let storage = Arc::new(MockArraySessionStorage::new("MOCKSESSID", None));
    let session = Arc::new(Session::new(storage, None, None, None).unwrap());
    request.set_session(session.clone());

    let utils = utils(get_url_generator("/foo/bar"), None);
    let mut sub_request = utils.create_request(&mut request, b"/foobar").unwrap();

    let sub_session = sub_request.get_session().unwrap();
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(&sub_session),
        Arc::as_ptr(&session)
    ));
}

#[rstest]
#[case::authentication_error(SecurityRequestAttributes::AUTHENTICATION_ERROR)]
#[case::access_denied_error(SecurityRequestAttributes::ACCESS_DENIED_ERROR)]
#[case::last_username(SecurityRequestAttributes::LAST_USERNAME)]
fn testCreateRequestPassesSecurityRequestAttributesToTheNewRequest(#[case] attribute: &str) {
    let mut request = get_request("/");
    request.attributes_mut().set(attribute, Value::from("foo"));

    let utils = utils(get_url_generator("/foo/bar"), None);
    let sub_request = utils.create_request(&mut request, b"/foobar").unwrap();

    assert!(Value::from("foo").identical(&sub_request.attributes().get(attribute, Value::Null)));
}

/// `Request::setTrustedProxies(['127.0.0.1'], HEADER_X_FORWARDED_PREFIX)`,
/// undone by the test's `tearDown()`.
struct TrustedProxies;

impl TrustedProxies {
    fn set() -> Self {
        Request::set_trusted_proxies(["127.0.0.1"], Request::HEADER_X_FORWARDED_PREFIX).unwrap();
        Self
    }
}

impl Drop for TrustedProxies {
    fn drop(&mut self) {
        Request::set_trusted_proxies(Vec::<PhpString>::new(), -1).unwrap();
    }
}

fn forwarded_prefix_request() -> Request {
    Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("GET")),
            server: php_array!["HTTP_X_FORWARDED_PREFIX" => "/foo"],
            ..Create::default()
        },
    )
    .unwrap()
}

#[test]
fn testCreateRequestFromPathHandlesTrustedHeaders() {
    let _trusted = TrustedProxies::set();

    let mut sub_request = HttpUtils::default()
        .create_request(&mut forwarded_prefix_request(), b"/")
        .unwrap();
    assert_eq!(
        "http://localhost/foo/",
        sub_request.get_uri().unwrap().to_string_lossy()
    );
}

#[test]
fn testCreateRequestFromRouteHandlesTrustedHeaders() {
    let _trusted = TrustedProxies::set();

    let mut request = forwarded_prefix_request();
    let mut routes = RouteCollection::new();
    routes.add("root", Route::new("/").unwrap(), 0);
    let url_generator = generator(routes, &mut request);

    let mut sub_request = HttpUtils::new(url_generator, None, None, None)
        .create_request(&mut request, b"root")
        .unwrap();
    assert_eq!(
        "http://localhost/foo/",
        sub_request.get_uri().unwrap().to_string_lossy()
    );
}

fn my_app_request(server: PhpArray) -> Request {
    Request::new(Parameters {
        server,
        ..Parameters::default()
    })
    .unwrap()
}

#[test]
fn testCreateRequestFromRoutePreservesScriptNameBaseUrl() {
    // Sub-directory install (Apache "Alias /myapp /var/www/myapp/public" + mod_rewrite).
    // The master request's base URL comes from SCRIPT_NAME, NOT from X-Forwarded-Prefix.
    // The sub-request created for a `form_login.use_forward` login MUST inherit that base
    // URL so the URL generator (re-initialized from the sub-request via
    // RouterListener::onKernelRequest) emits form action URLs prefixed with `/myapp`.
    let mut request = my_app_request(php_array![
        "REQUEST_URI" => "/myapp/",
        "SCRIPT_NAME" => "/myapp/index.php",
        "PHP_SELF" => "/myapp/index.php",
        "SCRIPT_FILENAME" => "/var/www/myapp/public/index.php",
    ]);
    assert_eq!("/myapp", request.get_base_url().unwrap().to_string_lossy());

    let mut routes = RouteCollection::new();
    routes.add("app_login", Route::new("/login").unwrap(), 0);
    let url_generator = generator(routes, &mut request);

    let mut sub_request = HttpUtils::new(url_generator, None, None, None)
        .create_request(&mut request, b"app_login")
        .unwrap();

    assert_eq!(
        "/myapp",
        sub_request.get_base_url().unwrap().to_string_lossy()
    );
    assert_eq!(
        "http://localhost/myapp/login",
        sub_request.get_uri().unwrap().to_string_lossy()
    );
}

#[test]
fn testCreateRequestFromRouteBehindProxyPreservesScriptNameBaseUrl() {
    // Sub-directory install (Apache "Alias /myapp …") behind a trusted proxy adding
    // an extra prefix: getBaseUrl() === "/proxy-prefix" + "/myapp". Only the
    // "/proxy-prefix" part may be dropped from the generated sub-request URI; the
    // "/myapp" part stays so the sub-request re-detects it from SCRIPT_NAME, and the
    // proxy prefix is re-added (not doubled) once the sub-request is processed.
    let _trusted = TrustedProxies::set();

    let mut request = my_app_request(php_array![
        "REQUEST_URI" => "/myapp/",
        "SCRIPT_NAME" => "/myapp/index.php",
        "PHP_SELF" => "/myapp/index.php",
        "SCRIPT_FILENAME" => "/var/www/myapp/public/index.php",
        "REMOTE_ADDR" => "127.0.0.1",
        "HTTP_X_FORWARDED_PREFIX" => "/proxy-prefix",
    ]);
    assert_eq!(
        "/proxy-prefix/myapp",
        request.get_base_url().unwrap().to_string_lossy()
    );

    let mut routes = RouteCollection::new();
    routes.add("app_login", Route::new("/login").unwrap(), 0);
    let url_generator = generator(routes, &mut request);

    let mut sub_request = HttpUtils::new(url_generator, None, None, None)
        .create_request(&mut request, b"app_login")
        .unwrap();

    assert_eq!(
        "/proxy-prefix/myapp",
        sub_request.get_base_url().unwrap().to_string_lossy()
    );
    assert_eq!(
        "http://localhost/proxy-prefix/myapp/login",
        sub_request.get_uri().unwrap().to_string_lossy()
    );
}

#[rstest]
#[case::root("/", "/", true)]
#[case::other("/", "/foo", false)]
#[case::encoded_space("/foo%20bar", "/foo bar", true)]
// Plus must not decoded to space
#[case::plus("/foo+bar", "/foo+bar", true)]
// Checking unicode
#[case::unicode("/%D0%B2%D1%85%D0%BE%D0%B4", "/вход", true)]
fn testCheckRequestPath(#[case] request_path: &str, #[case] path: &str, #[case] expected: bool) {
    let utils = utils(get_url_generator("/foo/bar"), None);

    assert_eq!(
        expected,
        utils
            .check_request_path(&mut get_request(request_path), path.as_bytes())
            .unwrap()
    );
}

fn resource_not_found() -> Throwable {
    Arc::new(RoutingError::new(RoutingClass::ResourceNotFound, ""))
}

fn method_not_allowed() -> Throwable {
    Arc::new(RoutingError::method_not_allowed(Vec::<&str>::new(), ""))
}

fn runtime_exception() -> Throwable {
    symfony_http_kernel::exception::PhpException::new(
        symfony_http_kernel::exception::PhpClass::RuntimeException,
        "",
    )
    .throwable()
}

#[test]
fn testCheckRequestPathWithUrlMatcherAndResourceNotFound() {
    let url_matcher = StubMatcher::new(false, Answer::Throws(resource_not_found));

    let utils = HttpUtils::new(None, matcher(&url_matcher), None, None);
    assert!(
        !utils
            .check_request_path(&mut get_request("/"), b"foobar")
            .unwrap()
    );
    assert_eq!(
        vec![PhpString::from("/")],
        *url_matcher.paths.lock().unwrap()
    );
    assert_eq!(1, url_matcher.calls());
}

#[test]
fn testCheckRequestPathWithUrlMatcherAndMethodNotAllowed() {
    let url_matcher = StubMatcher::new(true, Answer::Throws(method_not_allowed));

    let utils = HttpUtils::new(None, matcher(&url_matcher), None, None);
    assert!(
        !utils
            .check_request_path(&mut get_request("/"), b"foobar")
            .unwrap()
    );
    assert_eq!(1, url_matcher.calls());
}

#[test]
fn testCheckRequestPathWithUrlMatcherAndResourceFoundByUrl() {
    let url_matcher = StubMatcher::new(false, Answer::Returns(php_array!["_route" => "foobar"]));

    let utils = HttpUtils::new(None, matcher(&url_matcher), None, None);
    assert!(
        utils
            .check_request_path(&mut get_request("/foo/bar"), b"foobar")
            .unwrap()
    );
    assert_eq!(
        vec![PhpString::from("/foo/bar")],
        *url_matcher.paths.lock().unwrap()
    );
    assert_eq!(1, url_matcher.calls());
}

#[test]
fn testCheckRequestPathWithUrlMatcherAndResourceFoundByRequest() {
    let url_matcher = StubMatcher::new(true, Answer::Returns(php_array!["_route" => "foobar"]));

    let utils = HttpUtils::new(None, matcher(&url_matcher), None, None);
    assert!(
        utils
            .check_request_path(&mut get_request("/"), b"foobar")
            .unwrap()
    );
    assert_eq!(1, url_matcher.calls());
}

#[test]
fn testCheckRequestPathWithUrlMatcherLoadingException() {
    let url_matcher = StubMatcher::new(false, Answer::Throws(runtime_exception));

    let utils = HttpUtils::new(None, matcher(&url_matcher), None, None);

    let e = utils
        .check_request_path(&mut get_request("/"), b"foobar")
        .unwrap_err();
    assert!(instance_of(&*e, "RuntimeException"));
}

#[test]
fn testCheckRequestPathWithRequestAlreadyMatchedBefore() {
    let url_matcher = StubMatcher::new(true, Answer::Returns(PhpArray::new()));

    let mut request = get_request("/");
    request
        .attributes_mut()
        .set("_route", Value::from("route_name"));

    let utils = HttpUtils::new(None, matcher(&url_matcher), None, None);
    assert!(
        utils
            .check_request_path(&mut request, b"route_name")
            .unwrap()
    );
    assert!(!utils.check_request_path(&mut request, b"foobar").unwrap());
    assert_eq!(0, url_matcher.calls());
}

fn alias_routes(path: &str) -> RouteCollection {
    let mut routes = RouteCollection::new();
    routes.add("foobar", Route::new(path).unwrap(), 0);
    routes
        .add_alias(b"App\\Controller\\FooBarController", b"foobar")
        .unwrap();
    routes
}

#[test]
fn testCheckRequestPathWithRouteAlias() {
    let mut request = get_request("/foo/bar");
    request
        .attributes_mut()
        .set("_route", Value::from("foobar"));

    let mut routes = alias_routes("/foo/bar");
    routes.add("other", Route::new("/other").unwrap(), 0);

    let utils = HttpUtils::new(router(routes, &mut request), None, None, None);

    assert!(
        utils
            .check_request_path(&mut request, b"App\\Controller\\FooBarController")
            .unwrap()
    );
    assert!(!utils.check_request_path(&mut request, b"other").unwrap());
    assert!(
        !utils
            .check_request_path(&mut request, b"undefined")
            .unwrap()
    );
}

#[test]
fn testCheckRequestPathWithRouteAliasAndUrlMatcher() {
    let mut request = get_request("/foo/bar");

    let routes = alias_routes("/foo/bar");
    let url_matcher = StubMatcher::new(true, Answer::Returns(php_array!["_route" => "foobar"]));

    let utils = HttpUtils::new(
        router(routes, &mut request),
        matcher(&url_matcher),
        None,
        None,
    );

    assert!(
        utils
            .check_request_path(&mut request, b"App\\Controller\\FooBarController")
            .unwrap()
    );
}

#[test]
fn testCheckRequestPathWithRouteAliasAndParameters() {
    let mut request = get_request("/foo/bar");
    request
        .attributes_mut()
        .set("_route", Value::from("foobar"));
    request
        .attributes_mut()
        .set("_route_params", Value::Array(php_array!["name" => "bar"]));

    let routes = alias_routes("/foo/{name}");

    let utils = HttpUtils::new(router(routes, &mut request), None, None, None);

    assert!(
        utils
            .check_request_path(&mut request, b"App\\Controller\\FooBarController")
            .unwrap()
    );
}

#[test]
fn testCheckRequestPathWithRouteAliasAndParametersAndUrlMatcher() {
    let mut request = get_request("/foo/bar");

    let routes = alias_routes("/foo/{name}");
    let url_matcher = StubMatcher::new(
        true,
        Answer::Returns(php_array![
            "_route" => "foobar",
            "_controller" => "App\\Controller\\FooBarController::index",
            "name" => "bar",
        ]),
    );

    let utils = HttpUtils::new(
        router(routes, &mut request),
        matcher(&url_matcher),
        None,
        None,
    );

    assert!(
        utils
            .check_request_path(&mut request, b"App\\Controller\\FooBarController")
            .unwrap()
    );
}

/// `$this->createMock(LoggerInterface::class)`: `error()` is never called.
struct NoErrorLogger;

impl LoggerInterface for NoErrorLogger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        assert_ne!(LogLevel::Error, level, "{message}");
    }
}

/// `getRoutesWithRequirements()`.
fn routes_with_requirements() -> RouteCollection {
    let mut routes = RouteCollection::new();
    routes.add("check", Route::new("/check/{id}").unwrap(), 0);
    routes.add_alias(b"check_alias", b"check").unwrap();
    let cart = Arguments {
        defaults: php_array!["id" => Value::Null],
        requirements: php_array!["id" => "\\d+"],
        ..Arguments::default()
    };
    routes.add("cart", Route::with("/cart/{id}", cart).unwrap(), 0);
    routes
}

/// `getRoutesOnTheSamePath()`.
fn routes_on_the_same_path() -> RouteCollection {
    let route = |method: &str| {
        let arguments = Arguments {
            methods: vec![method.into()],
            ..Arguments::default()
        };
        Route::with("/logout", arguments).unwrap()
    };
    let mut routes = RouteCollection::new();
    routes.add("logout", route("POST"), 0);
    routes.add("logout_confirmation", route("GET"), 0);
    routes
        .add_alias(b"App\\Controller\\LogoutController", b"logout")
        .unwrap();
    routes
}

/// A request that matched `route` with `parameters`.
fn matched_request(path: &str, route: &str, parameters: PhpArray) -> Request {
    let mut request = get_request(path);
    request.attributes_mut().set("_route", Value::from(route));
    request
        .attributes_mut()
        .set("_route_params", Value::Array(parameters));
    request
}

/// `new UrlGenerator($this->getRoutesWithRequirements(), $context, $logger)`
/// with `setStrictRequirements(false)`.
fn lenient_generator(request: &mut Request) -> RoutingUrlGenerator {
    let mut context = RequestContext::default();
    context.from_request(request).unwrap();
    let mut generator = RoutingUrlGenerator::new(
        routes_with_requirements(),
        context,
        Some(Arc::new(NoErrorLogger)),
        None,
    );
    generator.set_strict_requirements(Some(false));
    generator
}

#[test]
fn testCheckRequestPathWithParametersNotMatchingTheRequirementsDoesNotLog() {
    let mut request = matched_request("/cart", "cart", php_array!["id" => Value::Null]);
    let generator = Arc::new(Mutex::new(lenient_generator(&mut request)));

    let utils = HttpUtils::new(Some(generator.clone()), None, None, None);

    assert!(!utils.check_request_path(&mut request, b"check").unwrap());
    assert_eq!(
        Some(false),
        generator.lock().unwrap().is_strict_requirements()
    );
}

#[test]
fn testCheckRequestPathThroughARouterWithParametersNotMatchingTheRequirementsDoesNotLog() {
    let mut request = matched_request("/cart", "cart", php_array!["id" => Value::Null]);
    let generator = Arc::new(StubRouter {
        generator: Mutex::new(lenient_generator(&mut request)),
        routes: routes_with_requirements(),
        configurable: true,
    });

    let utils = HttpUtils::new(Some(generator.clone()), None, None, None);

    assert!(!utils.check_request_path(&mut request, b"check").unwrap());
    assert_eq!(
        Some(false),
        generator.generator.lock().unwrap().is_strict_requirements()
    );

    let mut request = matched_request("/check/5", "check", php_array!["id" => "5"]);

    assert!(
        utils
            .check_request_path(&mut request, b"check_alias")
            .unwrap()
    );
}

#[test]
fn testCheckRequestPathWithRouteOnTheSamePathAndAnotherMethod() {
    let mut request = matched_request("/logout", "logout_confirmation", PhpArray::new());

    let url_generator = router(routes_on_the_same_path(), &mut request);
    let utils = HttpUtils::new(url_generator, None, None, None);

    let mut check = |path: &str| {
        utils
            .check_request_path(&mut request, path.as_bytes())
            .unwrap()
    };
    assert!(!check("logout"));
    assert!(!check("App\\Controller\\LogoutController"));
    assert!(check("logout_confirmation"));
}

#[test]
fn testCheckRequestPathWithRouteOnTheSamePathAndAnotherMethodAndUrlMatcher() {
    let mut request = get_request("/logout");

    let url_matcher = StubMatcher::new(
        true,
        Answer::Returns(php_array![
            "_route" => "logout_confirmation",
            "_controller" => "App\\Controller\\LogoutConfirmationController",
        ]),
    );

    let url_generator = router(routes_on_the_same_path(), &mut request);
    let utils = HttpUtils::new(url_generator, matcher(&url_matcher), None, None);

    assert!(!utils.check_request_path(&mut request, b"logout").unwrap());
    assert!(
        utils
            .check_request_path(&mut request, b"logout_confirmation")
            .unwrap()
    );
}

#[test]
fn testCheckRequestPathWithRouteOnTheSamePathAndUrlGeneratorOnly() {
    let mut request = get_request("/logout");
    request
        .attributes_mut()
        .set("_route", Value::from("logout_confirmation"));

    let generator = generator(routes_on_the_same_path(), &mut request);
    let utils = HttpUtils::new(generator, None, None, None);

    assert!(!utils.check_request_path(&mut request, b"logout").unwrap());
    assert!(
        utils
            .check_request_path(&mut request, b"logout_confirmation")
            .unwrap()
    );
}

#[test]
fn testCheckRequestPathWithLocalizedRoute() {
    // matching a localized route yields its canonical name
    let mut request = matched_request("/fr/connexion", "login", php_array!["_locale" => "fr"]);

    let route = |path: &str, locale: &str| {
        let arguments = Arguments {
            defaults: php_array!["_locale" => locale, "_canonical_route" => "login"],
            requirements: php_array!["_locale" => locale],
            ..Arguments::default()
        };
        Route::with(path, arguments).unwrap()
    };
    let mut routes = RouteCollection::new();
    routes.add("login.en", route("/en/login", "en"), 0);
    routes.add("login.fr", route("/fr/connexion", "fr"), 0);
    routes.add_alias(b"login_alias", b"login.fr").unwrap();

    let url_generator = router(routes, &mut request);
    let utils = HttpUtils::new(url_generator, None, None, None);

    let mut check = |path: &str| {
        utils
            .check_request_path(&mut request, path.as_bytes())
            .unwrap()
    };
    assert!(check("login"));
    assert!(check("login.fr"));
    assert!(check("login_alias"));
    assert!(!check("login.en"));
}

#[test]
fn testCheckPathWithoutRouteParam() {
    let url_matcher = StubMatcher::new(
        false,
        Answer::Returns(php_array!["_controller" => "PathController"]),
    );

    let utils = HttpUtils::new(None, matcher(&url_matcher), None, None);
    assert!(
        !utils
            .check_request_path(&mut get_request("/"), b"path/index.html")
            .unwrap()
    );
}

fn new_request() -> Request {
    Request::new(Parameters::default()).unwrap()
}

#[rstest]
#[case::path("/foo/bar", "/foo/bar")]
#[case::query_string("/foo/bar?param=value", "/foo/bar")]
fn testGenerateUriRemovesQueryString(#[case] generated: &'static str, #[case] expected: &str) {
    let utils = utils(get_url_generator(generated), None);
    assert_eq!(
        expected,
        utils
            .generate_uri(&mut new_request(), b"route_name")
            .unwrap()
            .to_string_lossy()
    );
}

#[rstest]
#[case::query_string("/foo/bar?param=value#fragment", "/foo/bar#fragment")]
#[case::fragment("/foo/bar#fragment", "/foo/bar#fragment")]
fn testGenerateUriPreservesFragment(#[case] generated: &'static str, #[case] expected: &str) {
    let utils = utils(get_url_generator(generated), None);
    assert_eq!(
        expected,
        utils
            .generate_uri(&mut new_request(), b"route_name")
            .unwrap()
            .to_string_lossy()
    );
}

/// `new class($object) implements \Stringable`.
#[derive(Debug)]
struct StringableUser {
    object: Value,
}

impl PhpObject for StringableUser {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        php_array!["object" => self.object.clone()]
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from("jane"))
    }
}

#[test]
fn testGenerateUriIgnoresAttributesThatCannotBeRouteParameters() {
    // `$object->self = $object` makes a cycle that Rust values cannot hold;
    // an object is skipped as a parameter whatever its properties.
    let object = StdClass::object(PhpArray::new());

    let user = Value::new_object(StringableUser {
        object: object.clone(),
    });

    let mut request = get_request("/fr/protected");
    request.attributes_mut().set("_locale", Value::from("fr"));
    request.attributes_mut().set("user", user.clone());
    request.attributes_mut().set("owner", user);
    request
        .attributes_mut()
        .set("objects", Value::Array(PhpArray::list([object.clone()])));
    request.attributes_mut().set("object", object);

    let mut routes = RouteCollection::new();
    routes.add("login", Route::new("/{_locale}/login/{user}").unwrap(), 0);

    let utils = HttpUtils::new(generator(routes, &mut request), None, None, None);

    assert_eq!(
        "http://localhost/fr/login/jane",
        utils
            .generate_uri(&mut request, b"login")
            .unwrap()
            .to_string_lossy()
    );
}

#[test]
fn testUrlGeneratorIsRequiredToGenerateUrl() {
    let e = HttpUtils::default()
        .generate_uri(&mut new_request(), b"route_name")
        .unwrap_err();
    assert!(instance_of(&*e, "LogicException"));
    assert_eq!(
        "You must provide a UrlGeneratorInterface instance to be able to use routes.",
        message_of(&*e).to_string_lossy()
    );
}
