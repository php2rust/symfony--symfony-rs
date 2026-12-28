//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\AnnotatedControllerTest.php
//! and of the test it inherits from
//! `Tests/Functional/AbstractAttributeRoutingTestCase.php`.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `AnnotatedController` test case (`functional_app`); the controller's
//! actions are `functional_test_bundle::annotated_controller_program()`.
//! The responses are also compared with PHP's
//! (`data/functional/AnnotatedController.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/AnnotatedControllerTest.php Tests/Functional/AbstractAttributeRoutingTestCase.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_http_kernel::program;

use super::functional_app::{data, with_test_case};
use super::functional_test_bundle::annotated_controller_program;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\AnnotatedControllerTest";

/// `getTestCaseApp()`.
const TEST_CASE_APP: &str = "AnnotatedController";

/// `getRoutes()`.
pub const ROUTES: [(&str, &str); 6] = [
    (
        "/null_request",
        "Symfony\\Component\\HttpFoundation\\Request",
    ),
    ("/null_argument", ""),
    ("/null_argument_with_route_param", ""),
    ("/null_argument_with_route_param/value", "value"),
    ("/argument_with_route_param_and_default", "value"),
    ("/argument_with_route_param_and_default/custom", "custom"),
];

/// `testAnnotatedController($path, $expectedValue)` for one route of the
/// test class `class` whose `getTestCaseApp()` is `app`: the response's
/// status code and content, and the URL the router generates for
/// `createTransaction()`.
pub fn annotated_controller(
    class: &'static str,
    app: &str,
    name: &str,
    path: &str,
) -> Option<(i64, String, String)> {
    program::declare(annotated_controller_program());
    with_test_case(class, name, |case| {
        let client = case
            .create_client(
                &php_array!["test_case" => app, "root_config" => "config.yml"],
                &PhpArray::new(),
            )
            .expect("createClient");
        let (status, content) = client.with_mut(|browser| {
            browser
                .request(
                    "GET",
                    &format!("/annotated{path}"),
                    RequestOptions::default(),
                )
                .expect("request");
            let response = browser.get_response().expect("getResponse");
            response.with(|r| {
                (
                    r.get_status_code(),
                    r.get_content()
                        .map_or_default(|c| c.to_string_lossy().into_owned()),
                )
            })
        });

        let router = case
            .with_test_container(|container| container.get("router", InvalidBehavior::Exception))
            .expect("getContainer")
            .expect("router");
        let Value::Object(router) = router else {
            panic!("router: {router:?}");
        };
        let url = router
            .call_method(
                "generate",
                &[Value::from(
                    "symfony_framework_tests_functional_test_annotated_createtransaction",
                )],
            )
            .expect("generate()")
            .expect("a URL");
        let url = url
            .to_php_string()
            .expect("a string")
            .to_string_lossy()
            .into_owned();
        (status, content, url)
    })
}

#[test]
fn testAnnotatedController() {
    for (i, (path, expected_value)) in ROUTES.into_iter().enumerate() {
        let Some((status, content, url)) =
            annotated_controller(CLASS, TEST_CASE_APP, &format!("route{i}"), path)
        else {
            return;
        };
        assert_eq!(200, status, "{path}");
        assert_eq!(expected_value, content, "{path}");
        assert_eq!("/annotated/create-transaction", url, "{path}");
    }
}

/// PHP's responses to the same requests, and the URL its router
/// generated.
#[test]
fn the_responses_are_php_s() {
    let recorded = &data(TEST_CASE_APP).expect("recorded")["kernels"]["config.yml"];
    for (i, (path, _)) in ROUTES.into_iter().enumerate() {
        let Some((status, content, url)) =
            annotated_controller(CLASS, TEST_CASE_APP, &format!("recorded{i}"), path)
        else {
            return;
        };
        let expected = &recorded["responses"][format!("/annotated{path}")];
        assert_eq!(expected[0].as_i64(), Some(status), "{path}");
        assert_eq!(expected[1].as_str(), Some(content.as_str()), "{path}");
        assert_eq!(recorded["generated"].as_str(), Some(url.as_str()), "{path}");
    }
}
