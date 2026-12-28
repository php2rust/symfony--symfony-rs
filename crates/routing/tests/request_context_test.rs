//! RequestContextTest.php at symfony/routing
//! a5496397cbc2be35e9fa19dd5bfccbf35ef73006. Names and assertions are
//! PHPUnit's; `#[TestWith]` cases run in a loop. `assertSame($context,
//! $context->setX())` (the fluent interface) compares the returned
//! reference with the context. `testPort` passes PHP's `'123'` and `'456'`
//! as the integers PHP's coercion makes of them before the call.
//! `testConstructParametersBcLayer` is a PHP subclass calling
//! `setParameters()` before the parent constructor (not applicable to a
//! Rust value; `n/a` in the manifest).
//!
//! Upstream: symfony/routing Tests/RequestContextTest.php

use php2rs_compatibility_tools::value::handle::Handle;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_routing::request_context::{RequestContext, RunWith, run_with};
use symfony_http_foundation::request::Request;

fn s(text: &str) -> PhpString {
    PhpString::from(text)
}

fn from_uri(uri: &[u8]) -> RequestContext {
    RequestContext::from_uri(uri, b"localhost", b"http", 80, 443)
}

#[test]
fn testConstruct() {
    let parameters: PhpArray = std::iter::once(("foo", Value::string("bar"))).collect();
    let request_context = RequestContext::new(
        "foo",
        "post",
        "foo.bar",
        "HTTPS",
        8080,
        444,
        "/baz",
        "bar=foobar",
        Some(parameters.clone()),
    );

    assert_eq!(s("foo"), *request_context.base_url());
    assert_eq!(s("POST"), *request_context.method());
    assert_eq!(s("foo.bar"), *request_context.host());
    assert_eq!(s("https"), *request_context.scheme());
    assert_eq!(8080, request_context.http_port());
    assert_eq!(444, request_context.https_port());
    assert_eq!(s("/baz"), *request_context.path_info());
    assert_eq!(s("bar=foobar"), *request_context.query_string());
    assert_eq!(parameters, *request_context.parameters());
}

#[test]
fn testFromUriWithBaseUrl() {
    let request_context = from_uri(b"https://test.com:444/index.php");

    assert_eq!(s("GET"), *request_context.method());
    assert_eq!(s("https"), *request_context.scheme());
    assert_eq!(s("test.com"), *request_context.host());
    assert_eq!(s("/index.php"), *request_context.base_url());
    assert_eq!(s("/"), *request_context.path_info());
    assert_eq!(80, request_context.http_port());
    assert_eq!(444, request_context.https_port());
}

#[test]
fn testFromUriWithTrailingSlash() {
    let request_context = from_uri(b"http://test.com:8080/");

    assert_eq!(s("http"), *request_context.scheme());
    assert_eq!(s("test.com"), *request_context.host());
    assert_eq!(8080, request_context.http_port());
    assert_eq!(443, request_context.https_port());
    assert_eq!(s(""), *request_context.base_url());
    assert_eq!(s("/"), *request_context.path_info());
}

#[test]
fn testFromUriWithoutTrailingSlash() {
    let request_context = from_uri(b"https://test.com");

    assert_eq!(s("https"), *request_context.scheme());
    assert_eq!(s("test.com"), *request_context.host());
    assert_eq!(s(""), *request_context.base_url());
    assert_eq!(s("/"), *request_context.path_info());
}

#[test]
fn testFromUriBeingEmpty() {
    let request_context = from_uri(b"");

    assert_eq!(s("http"), *request_context.scheme());
    assert_eq!(s("localhost"), *request_context.host());
    assert_eq!(s(""), *request_context.base_url());
    assert_eq!(s("/"), *request_context.path_info());
}

#[test]
fn testFromUriWithCaseInsensitiveScheme() {
    for (uri, fallback_scheme, expected_scheme, http_port, https_port) in [
        ("HTTP://test.com:8080/", "http", "http", 8080, 443),
        ("HtTpS://test.com:8443/", "http", "https", 80, 8443),
        ("//test.com:8443/", "HTTPS", "https", 80, 8443),
    ] {
        let context = RequestContext::from_uri(
            uri.as_bytes(),
            b"localhost",
            fallback_scheme.as_bytes(),
            80,
            443,
        );

        assert_eq!(s(expected_scheme), *context.scheme());
        assert_eq!(http_port, context.http_port());
        assert_eq!(https_port, context.https_port());
    }
}

#[test]
fn testFromBadUri() {
    let cases: [&[u8]; 10] = [
        b"http://foo.com\\bar",
        b"\\\\foo.com/bar",
        b"a\rb",
        b"a\nb",
        b"a\tb",
        b"\0foo",
        b"foo\0",
        b" foo",
        b"foo ",
        b":",
    ];
    for uri in cases {
        let context = from_uri(uri);

        assert_eq!(s("http"), *context.scheme(), "{uri:?}");
        assert_eq!(s("localhost"), *context.host(), "{uri:?}");
        assert_eq!(s(""), *context.base_url(), "{uri:?}");
        assert_eq!(s("/"), *context.path_info(), "{uri:?}");
    }
}

#[test]
fn testFromRequest() -> Result<(), Box<dyn std::error::Error>> {
    let mut request = Request::create("https://test.com:444/foo?bar=baz")?;
    let mut request_context = RequestContext::default();
    request_context.set_http_port(123);
    request_context.from_request(&mut request)?;

    assert_eq!(s(""), *request_context.base_url());
    assert_eq!(s("GET"), *request_context.method());
    assert_eq!(s("test.com"), *request_context.host());
    assert_eq!(s("https"), *request_context.scheme());
    assert_eq!(s("/foo"), *request_context.path_info());
    assert_eq!(s("bar=baz"), *request_context.query_string());
    assert_eq!(123, request_context.http_port());
    assert_eq!(444, request_context.https_port());

    let mut request = Request::create("http://test.com:8080/foo?bar=baz")?;
    let mut request_context = RequestContext::default();
    request_context.set_https_port(567);
    request_context.from_request(&mut request)?;

    assert_eq!(8080, request_context.http_port());
    assert_eq!(567, request_context.https_port());
    Ok(())
}

#[test]
fn testGetParameters() {
    let mut request_context = RequestContext::default();
    assert_eq!(PhpArray::new(), *request_context.parameters());

    let parameters: PhpArray = std::iter::once(("foo", Value::string("bar"))).collect();
    request_context.set_parameters(parameters.clone());
    assert_eq!(parameters, *request_context.parameters());
}

#[test]
fn testHasParameter() {
    let mut request_context = RequestContext::default();
    request_context.set_parameters(std::iter::once(("foo", Value::string("bar"))).collect());

    assert!(request_context.has_parameter(b"foo"));
    assert!(!request_context.has_parameter(b"baz"));
}

#[test]
fn testGetParameter() {
    let mut request_context = RequestContext::default();
    request_context.set_parameters(std::iter::once(("foo", Value::string("bar"))).collect());

    assert_eq!(
        Some(&Value::string("bar")),
        request_context.parameter(b"foo")
    );
    assert_eq!(None, request_context.parameter(b"baz"));
}

#[test]
fn testSetParameter() {
    let mut request_context = RequestContext::default();
    request_context.set_parameter(b"foo", Value::string("bar"));

    assert_eq!(
        Some(&Value::string("bar")),
        request_context.parameter(b"foo")
    );
}

#[test]
fn testMethod() {
    let mut request_context = RequestContext::default();
    request_context.set_method("post");

    assert_eq!(s("POST"), *request_context.method());
}

#[test]
fn testScheme() {
    let mut request_context = RequestContext::default();
    request_context.set_scheme("HTTPS");

    assert_eq!(s("https"), *request_context.scheme());
}

#[test]
fn testHost() {
    let mut request_context = RequestContext::default();
    request_context.set_host("eXampLe.com");

    assert_eq!(s("example.com"), *request_context.host());
}

#[test]
fn testQueryString() {
    let mut request_context = RequestContext::default();
    request_context.set_query_string(None::<&str>);

    assert_eq!(s(""), *request_context.query_string());
}

#[test]
fn testPort() {
    let mut request_context = RequestContext::default();
    request_context.set_http_port(123);
    request_context.set_https_port(456);

    assert_eq!(123, request_context.http_port());
    assert_eq!(456, request_context.https_port());
}

#[test]
fn testFluentInterface() {
    let mut request_context = RequestContext::default();
    let this: *const RequestContext = &raw const request_context;

    assert!(std::ptr::eq(this, request_context.set_base_url("/app.php")));
    assert!(std::ptr::eq(this, request_context.set_path_info("/index")));
    assert!(std::ptr::eq(this, request_context.set_method("POST")));
    assert!(std::ptr::eq(this, request_context.set_scheme("https")));
    assert!(std::ptr::eq(this, request_context.set_host("example.com")));
    assert!(std::ptr::eq(
        this,
        request_context.set_query_string(Some("foo=bar"))
    ));
    assert!(std::ptr::eq(this, request_context.set_http_port(80)));
    assert!(std::ptr::eq(this, request_context.set_https_port(443)));
    assert!(std::ptr::eq(
        this,
        request_context.set_parameters(PhpArray::new())
    ));
    assert!(std::ptr::eq(
        this,
        request_context.set_parameter(b"foo", Value::string("bar"))
    ));
}

fn full_context() -> RequestContext {
    RequestContext::new(
        "/app.php",
        "POST",
        "localhost",
        "http",
        8080,
        8443,
        "/index",
        "foo=bar",
        Some(std::iter::once(("_locale", Value::string("en"))).collect()),
    )
}

#[test]
fn testRunWithAppliesValuesAndRestoresThem() {
    let mut context = full_context();
    let returned = context.run_with(
        |context| {
            assert_eq!(s("acme.example.com"), *context.host());
            assert_eq!(s("https"), *context.scheme());
            assert_eq!(s("/other.php"), *context.base_url());
            "from the callback"
        },
        &RunWith {
            base_url: Some("/other.php"),
            host: Some("acme.example.com"),
            scheme: Some("https"),
            ..RunWith::default()
        },
    );

    assert_eq!("from the callback", returned);
    assert_eq!(full_context(), context);
}

#[test]
fn testRunWithLeavesNullArgumentsUnchanged() {
    let mut context = full_context();
    context.run_with(
        |context| {
            let mut expected = full_context();
            expected.set_host("acme.example.com");
            assert_eq!(expected, *context);
        },
        &on_host("acme.example.com"),
    );
    assert_eq!(full_context(), context);
}

fn on_host(host: &str) -> RunWith<'_> {
    RunWith {
        host: Some(host),
        ..RunWith::default()
    }
}

#[test]
fn testRunWithAcceptsEmptyValues() {
    let mut context = full_context();
    context.run_with(
        |context| {
            assert_eq!(s(""), *context.query_string());
            assert_eq!(PhpArray::new(), *context.parameters());
        },
        &RunWith {
            query_string: Some(""),
            parameters: Some(PhpArray::new()),
            ..RunWith::default()
        },
    );
    assert_eq!(full_context(), context);
}

/// The callback of a PHP exception is one that returns an error; a panic of
/// the callback also gives a shared context back.
#[test]
fn testRunWithRestoresOnException() {
    let mut context = full_context();
    let result: Result<(), &str> = context.run_with(
        |_| Err("Something went wrong."),
        &on_host("acme.example.com"),
    );
    assert_eq!(Err("Something went wrong."), result);
    assert_eq!(full_context(), context);

    let shared = Handle::new(full_context());
    let inside = shared.clone();
    let thread = std::thread::spawn(move || {
        run_with(
            &inside,
            || {
                inside.with(|context| assert_eq!(s("acme.example.com"), *context.host()));
                std::panic::resume_unwind(Box::new("Something went wrong."))
            },
            &on_host("acme.example.com"),
        )
    });
    assert!(thread.join().is_err());
    assert_eq!(full_context(), shared.get());
}

#[test]
fn testRunWithNests() {
    let context = Handle::new(full_context());
    let host = || context.with(|context| context.host().clone());
    run_with(
        &context,
        || {
            assert_eq!(s("a.example.com"), host());
            run_with(
                &context,
                || assert_eq!(s("b.example.com"), host()),
                &on_host("b.example.com"),
            );
            assert_eq!(s("a.example.com"), host());
        },
        &on_host("a.example.com"),
    );
    assert_eq!(full_context(), context.get());
}

#[test]
fn testRunWithDoesNotKeepChangesMadeByTheCallback() {
    let mut context = full_context();
    context.run_with(
        |context| {
            context.set_parameter(b"_locale", Value::string("fr"));
        },
        &on_host("acme.example.com"),
    );
    assert_eq!(full_context(), context);
}
