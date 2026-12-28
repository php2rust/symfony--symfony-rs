//! Port of Symfony\Component\Routing\Tests\Matcher\RedirectableCompiledUrlMatcherTest.php.
//!
//! Upstream: symfony/routing Tests/Matcher/RedirectableCompiledUrlMatcherTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_routing::compiled_url_matcher_dumper::CompiledUrlMatcherDumper;
use php2rs_rustfony_routing::redirectable_compiled_url_matcher::RedirectableCompiledUrlMatcher;
use php2rs_rustfony_routing::request_context::RequestContext;
use php2rs_rustfony_routing::route::{Arguments, Route};
use php2rs_rustfony_routing::route_collection::RouteCollection;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const URL_REDIRECT_ACTION: &str =
    "Symfony\\Component\\Routing\\Controller\\RedirectController::urlRedirectAction";

/// `getMatcher($routes, $context)`.
fn get_matcher(
    routes: RouteCollection,
    context: RequestContext,
) -> TestResult<RedirectableCompiledUrlMatcher> {
    let dumper = CompiledUrlMatcherDumper::new(routes);

    Ok(RedirectableCompiledUrlMatcher::new(
        dumper.get_compiled_routes()?,
        context,
    ))
}

#[test]
fn testRedirectWhenNoSlash() -> TestResult {
    let mut routes = RouteCollection::new();
    routes.add("foo", Route::new("/foo/")?, 0);

    let context = RequestContext::default();
    let matcher = get_matcher(routes, context.clone())?;

    let expected = php_array![
        "_controller" => URL_REDIRECT_ACTION,
        "path" => "/foo/",
        "permanent" => true,
        "scheme" => Value::Null,
        "httpPort" => context.http_port(),
        "httpsPort" => context.https_port(),
        "_route" => "foo",
        "_route_mapping" => PhpArray::new(),
    ];
    assert!(php2rs_compatibility_tools::value::vectors::phpunit_equals(
        &Value::Array(expected),
        &Value::Array(matcher.match_path(b"/foo")?)
    ));
    Ok(())
}

#[test]
fn testSchemeRedirect() -> TestResult {
    let mut routes = RouteCollection::new();
    routes.add(
        "foo",
        Route::with(
            "/foo",
            Arguments {
                schemes: vec!["https".into()],
                ..Arguments::default()
            },
        )?,
        0,
    );

    let context = RequestContext::default();
    let matcher = get_matcher(routes, context.clone())?;

    let expected = php_array![
        "_controller" => URL_REDIRECT_ACTION,
        "path" => "/foo",
        "permanent" => true,
        "scheme" => "https",
        "httpPort" => context.http_port(),
        "httpsPort" => context.https_port(),
        "_route" => "foo",
        "_route_mapping" => PhpArray::new(),
        "_scheme_redirect" => true,
    ];
    assert!(php2rs_compatibility_tools::value::vectors::phpunit_equals(
        &Value::Array(expected),
        &Value::Array(matcher.match_path(b"/foo")?)
    ));
    Ok(())
}

#[test]
fn testSlashRedirectIsNotFlaggedAsASchemeRedirect() -> TestResult {
    let mut routes = RouteCollection::new();
    routes.add("foo", Route::new("/foo/")?, 0);

    let matcher = get_matcher(routes, RequestContext::default())?;

    let parameters = matcher.match_path(b"/foo")?;
    assert_eq!(None, parameters.get(&Key::from("_scheme_redirect")));
    Ok(())
}

/// `provideLeadingDoubleSlash()`.
const LEADING_DOUBLE_SLASH: [(&str, &str, &str); 4] = [
    (
        "//evil.example/edit",
        "/%2Fevil.example/edit",
        "/evil.example",
    ),
    (
        "///evil.example/edit",
        "/%2F/evil.example/edit",
        "//evil.example",
    ),
    (
        "/\\evil.example/edit",
        "/%5Cevil.example/edit",
        "\\evil.example",
    ),
    (
        "/\t/evil.example/edit",
        "/\t%2Fevil.example/edit",
        "\t/evil.example",
    ),
];

/// The routes with `foo`: `/{slug}/edit`.
fn slug_routes(schemes: &[&str]) -> TestResult<RouteCollection> {
    let mut routes = RouteCollection::new();
    routes.add(
        "foo",
        Route::with(
            "/{slug}/edit",
            Arguments {
                requirements: php_array!["slug" => ".+"],
                schemes: schemes.iter().map(|s| (*s).into()).collect(),
                ..Arguments::default()
            },
        )?,
        0,
    );
    Ok(routes)
}

#[test]
fn testTrailingSlashRedirectEncodesLeadingDoubleSlash() -> TestResult {
    for (pathinfo, redirect_path, slug) in LEADING_DOUBLE_SLASH {
        let matcher = get_matcher(slug_routes(&[])?, RequestContext::default())?;

        let parameters = matcher.match_path(format!("{pathinfo}/").as_bytes())?;
        assert_eq!(
            Some(&Value::from(redirect_path)),
            parameters.get(&Key::from("path"))
        );
        assert_eq!(
            php_array!["_route" => "foo", "slug" => slug],
            matcher.match_path(redirect_path.as_bytes())?
        );
    }
    Ok(())
}

#[test]
fn testSchemeRedirectEncodesLeadingDoubleSlash() -> TestResult {
    for (pathinfo, redirect_path, slug) in LEADING_DOUBLE_SLASH {
        let matcher = get_matcher(slug_routes(&["https"])?, RequestContext::default())?;

        let parameters = matcher.match_path(pathinfo.as_bytes())?;
        assert_eq!(
            Some(&Value::from(redirect_path)),
            parameters.get(&Key::from("path"))
        );
        assert_eq!(
            Some(&Value::from("https")),
            parameters.get(&Key::from("scheme"))
        );

        let context = RequestContext::new("", "GET", "localhost", "https", 80, 443, "/", "", None);
        let matcher = get_matcher(slug_routes(&["https"])?, context)?;
        assert_eq!(
            php_array!["_route" => "foo", "slug" => slug],
            matcher.match_path(redirect_path.as_bytes())?
        );
    }
    Ok(())
}
