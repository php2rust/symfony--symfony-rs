//! `HttpFoundation`'s UrlHelperTest.php at symfony/http-foundation 934f61e2.
//! Names, data and assertions are PHPUnit's. It lives here because it
//! needs Routing's `RequestContext`, and Routing depends on
//! `HttpFoundation`. The anonymous `RequestContextAwareInterface` is a
//! provider that hands out the context it holds.
//!
//! Upstream: symfony/http-foundation Tests/UrlHelperTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, Value};
use php2rs_rustfony_routing::request_context::RequestContext;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::url_helper::{UrlContext, UrlContextProvider, UrlHelper};

fn stack_with(request: Request) -> RequestStack {
    let stack = RequestStack::default();
    stack.push(Handle::new(request));
    stack
}

fn absolute(helper: &UrlHelper, path: &str) -> String {
    String::from_utf8(
        helper
            .get_absolute_url(path.as_bytes())
            .unwrap()
            .as_bytes()
            .to_vec(),
    )
    .unwrap()
}

/// `getGenerateAbsoluteUrlData()`.
const ABSOLUTE_URL_DATA: [(&str, &str, &str); 20] = [
    ("http://localhost/foo.png", "/foo.png", "/foo/bar.html"),
    ("http://localhost/foo/foo.png", "foo.png", "/foo/bar.html"),
    ("http://localhost/foo/foo.png", "foo.png", "/foo/bar"),
    ("http://localhost/foo/bar/foo.png", "foo.png", "/foo/bar/"),
    (
        "http://localhost/login?next=https://example.com/baz",
        "/login?next=https://example.com/baz",
        "/foo/bar",
    ),
    (
        "http://localhost/foo/login?next=https://example.com/baz",
        "login?next=https://example.com/baz",
        "/foo/bar",
    ),
    ("http://example.com/baz", "http://example.com/baz", "/"),
    ("https://example.com/baz", "https://example.com/baz", "/"),
    ("//example.com/baz", "//example.com/baz", "/"),
    ("http://localhost/foo/bar?baz", "?baz", "/foo/bar"),
    ("http://localhost/foo/bar?baz=1", "?baz=1", "/foo/bar?foo=1"),
    (
        "http://localhost/foo/baz?baz=1",
        "baz?baz=1",
        "/foo/bar?foo=1",
    ),
    ("http://localhost/foo/bar#baz", "#baz", "/foo/bar"),
    ("http://localhost/foo/bar?0#baz", "#baz", "/foo/bar?0"),
    (
        "http://localhost/foo/bar?baz=1#baz",
        "?baz=1#baz",
        "/foo/bar?foo=1",
    ),
    (
        "http://localhost/foo/baz?baz=1#baz",
        "baz?baz=1#baz",
        "/foo/bar?foo=1",
    ),
    ("http://localhost/foo/bar", "", "/foo/bar"),
    ("http://localhost/foo/bar?foo=1", "", "/foo/bar?foo=1"),
    (
        "mailto:hello@example.localhost",
        "mailto:hello@example.localhost",
        "/",
    ),
    ("tel:123", "tel:123", "/"),
];

#[test]
fn testGenerateAbsoluteUrl() {
    for (expected, path, pathinfo) in ABSOLUTE_URL_DATA {
        let helper = UrlHelper::new(stack_with(Request::create(pathinfo).unwrap()), None);
        assert_eq!(absolute(&helper, path), expected, "{path} on {pathinfo}");
    }
}

/// `getGenerateAbsoluteUrlRequestContextData()`.
const REQUEST_CONTEXT_DATA: [(&str, &str, &str, &str, i64, i64, &str); 9] = [
    (
        "/foo.png",
        "/foo",
        "localhost",
        "http",
        80,
        443,
        "http://localhost/foo.png",
    ),
    (
        "foo.png",
        "/foo",
        "localhost",
        "http",
        80,
        443,
        "http://localhost/foo/foo.png",
    ),
    (
        "foo.png",
        "/foo/bar/",
        "localhost",
        "http",
        80,
        443,
        "http://localhost/foo/bar/foo.png",
    ),
    (
        "/foo.png",
        "/foo",
        "localhost",
        "https",
        80,
        443,
        "https://localhost/foo.png",
    ),
    (
        "foo.png",
        "/foo",
        "localhost",
        "https",
        80,
        443,
        "https://localhost/foo/foo.png",
    ),
    (
        "foo.png",
        "/foo/bar/",
        "localhost",
        "https",
        80,
        443,
        "https://localhost/foo/bar/foo.png",
    ),
    (
        "/foo.png",
        "/foo",
        "localhost",
        "http",
        443,
        80,
        "http://localhost:443/foo.png",
    ),
    (
        "/foo.png",
        "/foo",
        "localhost",
        "https",
        443,
        80,
        "https://localhost:80/foo.png",
    ),
    (
        "/login?next=https://example.com/baz",
        "/foo",
        "localhost",
        "https",
        80,
        443,
        "https://localhost/login?next=https://example.com/baz",
    ),
];

#[test]
fn testGenerateAbsoluteUrlWithRequestContext() {
    for (path, base_url, host, scheme, http_port, https_port, expected) in REQUEST_CONTEXT_DATA {
        let request_context = RequestContext::new(
            base_url, "GET", host, scheme, http_port, https_port, path, "", None,
        );
        let helper = UrlHelper::new(RequestStack::default(), Some(Arc::new(request_context)));
        assert_eq!(absolute(&helper, path), expected);
    }
}

/// The anonymous class implementing `RequestContextAwareInterface`.
#[derive(Debug)]
struct ContextAware {
    request_context: Mutex<RequestContext>,
}

impl ContextAware {
    fn get_context(&self) -> RequestContext {
        self.request_context.lock().unwrap().clone()
    }
}

impl UrlContextProvider for ContextAware {
    fn url_context(&self) -> UrlContext {
        self.get_context().url_context()
    }
}

#[test]
fn testGenerateAbsoluteUrlWithRequestContextAwareInterface() {
    for (path, base_url, host, scheme, http_port, https_port, expected) in REQUEST_CONTEXT_DATA {
        let request_context = RequestContext::new(
            base_url, "GET", host, scheme, http_port, https_port, path, "", None,
        );
        let context_aware = ContextAware {
            request_context: Mutex::new(request_context),
        };
        let helper = UrlHelper::new(RequestStack::default(), Some(Arc::new(context_aware)));
        assert_eq!(absolute(&helper, path), expected);
    }
}

#[test]
fn testGenerateAbsoluteUrlWithoutRequestAndRequestContext() {
    for (path, ..) in REQUEST_CONTEXT_DATA {
        let helper = UrlHelper::new(RequestStack::default(), None);
        assert_eq!(absolute(&helper, path), path);
    }
}

#[test]
fn testGenerateAbsoluteUrlWithRequestContextAndBaseUrl() {
    let request_context = Arc::new(Mutex::new(RequestContext::new(
        "/app.php",
        "GET",
        "example.test",
        "https",
        80,
        443,
        "/foo",
        "",
        None,
    )));
    request_context
        .lock()
        .unwrap()
        .set_query_string(Some("a=1"));
    let helper = UrlHelper::new(RequestStack::default(), Some(request_context.clone()));

    assert_eq!(
        absolute(&helper, "?b=2"),
        "https://example.test/app.php/foo?b=2"
    );
    assert_eq!(
        absolute(&helper, "#hash"),
        "https://example.test/app.php/foo?a=1#hash"
    );
    assert_eq!(
        absolute(&helper, ""),
        "https://example.test/app.php/foo?a=1"
    );

    request_context.lock().unwrap().set_path_info("foo");
    assert_eq!(
        absolute(&helper, "?b=2"),
        "https://example.test/app.php/foo?b=2"
    );
}

fn set_server(request: &mut Request, entries: &[(&str, &str)]) {
    for (key, value) in entries {
        request.server_mut().set(key, Value::from(*value));
    }
}

#[test]
fn testGenerateAbsoluteUrlWithQueryAndScriptFileName() {
    let mut request = Request::create("http://localhost/index.php/foo?x=1").unwrap();
    set_server(
        &mut request,
        &[
            ("SCRIPT_NAME", "/index.php"),
            ("SCRIPT_FILENAME", "/var/www/index.php"),
        ],
    );
    let helper = UrlHelper::new(stack_with(request), None);

    assert_eq!(
        absolute(&helper, "?b=2"),
        "http://localhost/index.php/foo?b=2"
    );
}

/// `Request::setTrustedProxies([], -1)` when the test ends, as its
/// `finally` does.
struct ResetTrustedProxies;

impl Drop for ResetTrustedProxies {
    fn drop(&mut self) {
        Request::set_trusted_proxies(Vec::<&str>::new(), -1).unwrap();
    }
}

#[test]
fn testGenerateAbsoluteUrlWithTrustedPrefix() {
    Request::set_trusted_proxies(["127.0.0.1"], Request::HEADER_X_FORWARDED_PREFIX).unwrap();
    let _finally = ResetTrustedProxies;

    let server: PhpArray =
        std::iter::once((Key::from("HTTP_X_FORWARDED_PREFIX"), Value::from("/sub"))).collect();
    let request = Request::create_with(
        "http://localhost/foo?x=1",
        Create {
            server,
            ..Create::default()
        },
    )
    .unwrap();
    let helper = UrlHelper::new(stack_with(request), None);

    assert_eq!(absolute(&helper, "#h"), "http://localhost/sub/foo?x=1#h");
    assert_eq!(absolute(&helper, "?b=2"), "http://localhost/sub/foo?b=2");
    assert_eq!(absolute(&helper, ""), "http://localhost/sub/foo?x=1");
}

#[test]
fn testGenerateAbsoluteUrlWhenRequestingTheScriptName() {
    let mut request = Request::create("http://localhost/index.php?x=1").unwrap();
    set_server(
        &mut request,
        &[
            ("SCRIPT_NAME", "/index.php"),
            ("SCRIPT_FILENAME", "/var/www/index.php"),
        ],
    );
    let helper = UrlHelper::new(stack_with(request), None);

    assert_eq!(absolute(&helper, "#h"), "http://localhost/index.php?x=1#h");
    assert_eq!(absolute(&helper, "?b=2"), "http://localhost/index.php?b=2");
    assert_eq!(absolute(&helper, ""), "http://localhost/index.php?x=1");
}

#[test]
fn testGenerateAbsoluteUrlWithScriptFileName() {
    let mut request = Request::create("http://localhost/app/web/app_dev.php").unwrap();
    set_server(
        &mut request,
        &[("SCRIPT_FILENAME", "/var/www/app/web/app_dev.php")],
    );
    let helper = UrlHelper::new(stack_with(request), None);

    assert_eq!(
        absolute(&helper, "/app/web/bundles/framework/css/structure.css"),
        "http://localhost/app/web/bundles/framework/css/structure.css"
    );
}

#[test]
fn testGenerateRelativePath() {
    for (expected, path, pathinfo) in [
        ("../foo.png", "/foo.png", "/foo/bar.html"),
        ("../baz/foo.png", "/baz/foo.png", "/foo/bar.html"),
        ("baz/foo.png", "baz/foo.png", "/foo/bar.html"),
        (r"./\\example.com", r"/foo/\\example.com", "/foo/bar.html"),
        (
            "../login?next=https://example.com/baz",
            "/login?next=https://example.com/baz",
            "/foo/bar.html",
        ),
        ("http://example.com/baz", "http://example.com/baz", "/"),
        ("https://example.com/baz", "https://example.com/baz", "/"),
        ("//example.com/baz", "//example.com/baz", "/"),
    ] {
        let helper = UrlHelper::new(stack_with(Request::create(pathinfo).unwrap()), None);
        let actual = helper.get_relative_path(path.as_bytes()).unwrap();
        assert_eq!(
            actual.as_bytes(),
            expected.as_bytes(),
            "{path} on {pathinfo}"
        );
    }
}
