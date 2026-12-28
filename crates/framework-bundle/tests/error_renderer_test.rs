//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ErrorRendererTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `ErrorHandler`
//! test case (`functional_app`). The `error_renderer.default` service
//! makes its renderer when it first renders: the test reads the class
//! from what it renders, HTML or not. The class is also compared with
//! PHP's (`data/functional/ErrorHandler.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ErrorRendererTest.php

use php2rs_compatibility_tools::value::{Thrown, php_array};
use php2rs_rustfony_framework_bundle::test::TestContainer;
use rstest::rstest;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_http_kernel::services::ErrorRendererObject;

use super::functional_app::{data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ErrorRendererTest";

#[rstest]
#[case::with_debug(true, "CliErrorRenderer")]
#[case::without_debug(false, "HtmlErrorRenderer")]
fn testCliModeErrorRenderer(#[case] debug: bool, #[case] expected_class: &str) {
    let (environment, kernel) = if debug {
        ("cli_debug", "config.yml cli debug")
    } else {
        ("cli", "config.yml cli")
    };
    let recorded = &data("ErrorHandler").expect("recorded")["kernels"][kernel]["error_renderer"];
    assert_eq!(
        Some(format!(
            "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\{expected_class}"
        ))
        .as_deref(),
        recorded.as_str()
    );
    with_test_case(CLASS, environment, |case| {
        case.globals().server.insert(
            "APP_RUNTIME_MODE",
            php2rs_compatibility_tools::value::Value::from("web=0"),
        );
        case.boot_kernel(&php_array![
            "test_case" => "ErrorHandler",
            "root_config" => "config.yml",
            "environment" => environment,
            "debug" => debug,
        ])
        .expect("bootKernel");
        let container = case.get_container().expect("getContainer");
        let renderer = TestContainer::from_value(&container)
            .expect("the test container")
            .get("error_renderer.default", InvalidBehavior::Exception)
            .expect("error_renderer.default")
            .expect("error_renderer.default");
        let flattened = ErrorRendererObject::of(&renderer)
            .expect("an error renderer")
            .render(&Thrown::new("Error", "test", 0))
            .expect("render");
        let html = flattened
            .get_as_string()
            .to_string_lossy()
            .contains("<!DOCTYPE html>");
        assert_eq!(expected_class == "HtmlErrorRenderer", html);
    });
}
