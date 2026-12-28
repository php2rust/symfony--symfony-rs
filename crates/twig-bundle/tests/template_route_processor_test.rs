//! Port of Symfony\Bundle\TwigBundle\Tests\Routing\TemplateRouteProcessorTest.php.
//!
//! Upstream: symfony/twig-bundle Tests/Routing/TemplateRouteProcessorTest.php

use php2rs_compatibility_tools::value::{PhpArray, Thrown, php_array};
use php2rs_rustfony_twig_bundle::controller::template_controller;
use php2rs_rustfony_twig_bundle::routing::TemplateRouteProcessor;
use symfony_routing::route::Route;
use symfony_routing::route_collection::RouteCollection;

fn route(path: &str, defaults: &PhpArray) -> Route {
    let mut route = Route::new(path).unwrap();
    route.set_defaults(defaults).unwrap();
    route
}

/// `process($routes)`.
fn process(routes: Vec<(&str, Route)>) -> Result<RouteCollection, Thrown> {
    let mut collection = RouteCollection::new();
    for (name, route) in routes {
        collection.add(name, route, 0);
    }

    TemplateRouteProcessor::invoke(&mut collection)?;

    Ok(collection)
}

/// `$routes->get($name)->getDefaults()`.
fn defaults(routes: &RouteCollection, name: &str) -> PhpArray {
    routes
        .get(name.as_bytes())
        .unwrap()
        .expect("the route")
        .defaults()
        .clone()
}

#[test]
fn testTemplateDefaultIsRenderedByTemplateController() {
    let routes = process(vec![
        (
            "faq",
            route(
                "/faq.html",
                &php_array!["_template" => "pages/faq.html.twig", "maxAge" => 300],
            ),
        ),
        (
            "blog",
            route(
                "/blog",
                &php_array!["_controller" => "App\\Controller\\BlogController::index"],
            ),
        ),
    ])
    .unwrap();

    assert_eq!(
        php_array![
            "_controller" => format!("{}::templateAction", template_controller::CLASS),
            "template" => "pages/faq.html.twig",
            "maxAge" => 300,
        ],
        defaults(&routes, "faq")
    );
    assert_eq!(
        php_array!["_controller" => "App\\Controller\\BlogController::index"],
        defaults(&routes, "blog")
    );
}

#[test]
fn testControllerWinsOverTemplateDefault() {
    let expected = php_array![
        "_template" => "pages/faq.html.twig",
        "_controller" => "App\\Controller\\PageController::faq",
    ];
    let routes = process(vec![("faq", route("/faq.html", &expected))]).unwrap();

    assert_eq!(expected, defaults(&routes, "faq"));
}

#[test]
fn testTemplateDefaultConflictsWithTemplateArgument() {
    let error = process(vec![(
        "faq",
        route(
            "/faq.html",
            &php_array![
                "_template" => "pages/faq.html.twig",
                "template" => "pages/other.html.twig",
            ],
        ),
    )])
    .map(drop)
    .unwrap_err();

    assert_eq!("InvalidArgumentException", error.class);
    assert_eq!(
        "The route \"faq\" must not define both the \"_template\" default and the \"template\" default.",
        error.message.to_string()
    );
}

#[test]
fn testTemplateDefaultConflictsWithTemplatePlaceholder() {
    let error = process(vec![(
        "page",
        route(
            "/pages/{template}",
            &php_array!["_template" => "pages/faq.html.twig"],
        ),
    )])
    .map(drop)
    .unwrap_err();

    assert_eq!("InvalidArgumentException", error.class);
    assert_eq!(
        "The route \"page\" must not define both the \"_template\" default and a \"{template}\" placeholder.",
        error.message.to_string()
    );
}
