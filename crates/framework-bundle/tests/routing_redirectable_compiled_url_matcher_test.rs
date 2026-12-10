//! Port of Symfony\Bundle\FrameworkBundle\Tests\Routing\RedirectableCompiledUrlMatcherTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Routing/RedirectableCompiledUrlMatcherTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_framework_bundle::routing::RedirectableCompiledUrlMatcher;
use symfony_routing::compiled_url_matcher_dumper::CompiledUrlMatcherDumper;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route::{Arguments, Route};
use symfony_routing::route_collection::RouteCollection;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const URL_REDIRECT_ACTION: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\RedirectController::urlRedirectAction";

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
    assert!(php_value::vectors::phpunit_equals(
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

    let mut parameters = matcher.match_path(b"/foo")?;
    // symfony/routing >= 8.2 flags the scheme redirect for the router listener
    parameters.remove(&php_value::Key::from("_scheme_redirect"));

    let expected = php_array![
        "_controller" => URL_REDIRECT_ACTION,
        "path" => "/foo",
        "permanent" => true,
        "scheme" => "https",
        "httpPort" => context.http_port(),
        "httpsPort" => context.https_port(),
        "_route" => "foo",
        "_route_mapping" => PhpArray::new(),
    ];
    assert!(php_value::vectors::phpunit_equals(
        &Value::Array(expected),
        &Value::Array(parameters)
    ));
    Ok(())
}
