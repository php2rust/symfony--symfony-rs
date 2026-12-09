//! HttpFoundationExtensionTest.php at symfony/twig-bridge 934f61e2. Names,
//! data and assertions are PHPUnit's.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/HttpFoundationExtensionTest.php

use std::sync::Arc;

use php_value::{Handle, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::url_helper::UrlHelper;
use symfony_routing::request_context::RequestContext;
use symfony_twig_bridge::extension::HttpFoundationExtension;

fn stack_with(request: Request) -> RequestStack {
    let stack = RequestStack::default();
    stack.push(Handle::new(request));
    stack
}

fn absolute(extension: &HttpFoundationExtension, path: &str) -> String {
    let url = extension.generate_absolute_url(path.as_bytes()).unwrap();
    String::from_utf8(url.as_bytes().to_vec()).unwrap()
}

#[test]
fn testGenerateAbsoluteUrl() {
    // getGenerateAbsoluteUrlData()
    for (expected, path, pathinfo) in [
        ("http://localhost/foo.png", "/foo.png", "/foo/bar.html"),
        ("http://localhost/foo/foo.png", "foo.png", "/foo/bar.html"),
        ("http://localhost/foo/foo.png", "foo.png", "/foo/bar"),
        ("http://localhost/foo/bar/foo.png", "foo.png", "/foo/bar/"),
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
    ] {
        let stack = stack_with(Request::create(pathinfo).unwrap());
        let extension = HttpFoundationExtension::new(UrlHelper::new(stack, None));
        assert_eq!(absolute(&extension, path), expected, "{path} on {pathinfo}");
    }
}

/// `getGenerateAbsoluteUrlRequestContextData()`.
const REQUEST_CONTEXT_DATA: [(&str, &str, &str, &str, i64, i64, &str); 8] = [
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
];

#[test]
fn testGenerateAbsoluteUrlWithRequestContext() {
    for (path, base_url, host, scheme, http_port, https_port, expected) in REQUEST_CONTEXT_DATA {
        let request_context = RequestContext::new(
            base_url, "GET", host, scheme, http_port, https_port, path, "", None,
        );
        let extension = HttpFoundationExtension::new(UrlHelper::new(
            RequestStack::default(),
            Some(Arc::new(request_context)),
        ));
        assert_eq!(absolute(&extension, path), expected);
    }
}

#[test]
fn testGenerateAbsoluteUrlWithoutRequestAndRequestContext() {
    for (path, ..) in REQUEST_CONTEXT_DATA {
        let extension = HttpFoundationExtension::new(UrlHelper::new(RequestStack::default(), None));
        assert_eq!(absolute(&extension, path), path);
    }
}

#[test]
fn testGenerateAbsoluteUrlWithScriptFileName() {
    let mut request = Request::create("http://localhost/app/web/app_dev.php").unwrap();
    request.server_mut().set(
        "SCRIPT_FILENAME",
        Value::from("/var/www/app/web/app_dev.php"),
    );
    let extension = HttpFoundationExtension::new(UrlHelper::new(stack_with(request), None));

    assert_eq!(
        absolute(&extension, "/app/web/bundles/framework/css/structure.css"),
        "http://localhost/app/web/bundles/framework/css/structure.css"
    );
}

#[test]
fn testGenerateRelativePath() {
    // getGenerateRelativePathData()
    for (expected, path, pathinfo) in [
        ("../foo.png", "/foo.png", "/foo/bar.html"),
        ("../baz/foo.png", "/baz/foo.png", "/foo/bar.html"),
        ("baz/foo.png", "baz/foo.png", "/foo/bar.html"),
        ("http://example.com/baz", "http://example.com/baz", "/"),
        ("https://example.com/baz", "https://example.com/baz", "/"),
        ("//example.com/baz", "//example.com/baz", "/"),
    ] {
        let stack = stack_with(Request::create(pathinfo).unwrap());
        let extension = HttpFoundationExtension::new(UrlHelper::new(stack, None));
        let actual = extension.generate_relative_path(path.as_bytes()).unwrap();
        assert_eq!(
            actual.as_bytes(),
            expected.as_bytes(),
            "{path} on {pathinfo}"
        );
    }
}
