//! HttpFoundationExtensionTest.php at symfony/twig-bridge 934f61e2. Names,
//! data and assertions are PHPUnit's.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/HttpFoundationExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc"
)]

use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::html::{html_entity_decode, htmlspecialchars};
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::uri_signer::{DefaultExpiration, Expiration, UriSigner};
use symfony_http_foundation::url_helper::UrlHelper;
use symfony_routing::request_context::RequestContext;
use symfony_twig_bridge::extension::HttpFoundationExtension;

use crate::callables::environment;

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

fn uri_signer() -> UriSigner {
    UriSigner::new("secret", None, None, None).unwrap()
}

/// `renderTemplate($template, $context, $signer)`.
fn render_template(template: &str, context: PhpArray, signer: &Arc<UriSigner>) -> Vec<u8> {
    let stack = stack_with(Request::create("https://example.com/").unwrap());

    let twig = environment(Rc::new(
        HttpFoundationExtension::new(UrlHelper::new(stack, None))
            .with_uri_signer(Some(Arc::clone(signer))),
    ));

    twig.render(template.as_bytes(), context).unwrap()
}

/// `provideSignUrlTemplates()`.
#[rstest]
#[case::timestamp("sign_url_timestamp", PhpArray::new())]
#[case::date_function("sign_url_date", PhpArray::new())]
#[case::date_time_interface("sign_url_date_time", php_array![
    "url" => "https://example.com/ticket/42?lang=en",
    "expiration" => Value::new_object(DateTimeImmutable::create_from_timestamp(2_000_000_000).unwrap()),
])]
#[case::absolute_url_function("sign_url_absolute_url", PhpArray::new())]
fn testSignUrl(#[case] template: &str, #[case] context: PhpArray) {
    let signer = Arc::new(uri_signer());

    let signed = signer
        .sign(
            b"https://example.com/ticket/42?lang=en",
            Some(&Expiration::Timestamp(2_000_000_000)),
            None,
        )
        .unwrap();
    assert_eq!(
        htmlspecialchars(signed.as_bytes()),
        render_template(template, context, &signer)
    );
}

#[test]
fn testSignUrlWithTheDefaultExpiration() {
    let signer = Arc::new(
        UriSigner::new("secret", Some("_hash"), Some("_expiration"), None)
            .unwrap()
            .with_default_expiration(Some(DefaultExpiration::Seconds(3600))),
    );

    let url = html_entity_decode(&render_template(
        "sign_url_default_expiration",
        PhpArray::new(),
        &signer,
    ));

    assert!(url.starts_with(b"https://example.com/ticket/42?"));
    assert!(signer.check(&url, None).unwrap());
}

/// `provideNonAbsoluteUrls()`.
#[rstest]
#[case::path("/ticket/42")]
#[case::relative_path("ticket/42")]
#[case::scheme_relative_url("//example.com/ticket/42")]
fn testSignUrlRequiresAnAbsoluteUrl(#[case] url: &str) {
    let extension = HttpFoundationExtension::new(UrlHelper::new(RequestStack::default(), None))
        .with_uri_signer(Some(Arc::new(uri_signer())));

    let error = extension
        .sign_url(url.as_bytes(), Some(&Expiration::Timestamp(2_000_000_000)))
        .unwrap_err();

    assert_eq!("InvalidArgumentException", error.class());
    assert!(String::from_utf8_lossy(error.message()).contains(&format!(
        "The \"sign_url\" filter requires an absolute URL, \"{url}\" given."
    )));
}

#[test]
fn testSignUrlRequiresAUriSigner() {
    let extension = HttpFoundationExtension::new(UrlHelper::new(RequestStack::default(), None));

    let error = extension
        .sign_url(
            b"https://example.com/ticket/42",
            Some(&Expiration::Timestamp(2_000_000_000)),
        )
        .unwrap_err();

    assert_eq!("LogicException", error.class());
    assert_eq!(
        "The \"sign_url\" filter requires an instance of \"Symfony\\Component\\HttpFoundation\\UriSigner\".",
        String::from_utf8_lossy(error.message())
    );
}
