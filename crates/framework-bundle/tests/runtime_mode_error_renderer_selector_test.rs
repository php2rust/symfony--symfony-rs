//! Port of Symfony\Bundle\FrameworkBundle\Tests\ErrorHandler\ErrorRenderer\RuntimeModeErrorRendererSelectorTest.php.
//!
//! The selected renderer calls its closure when it first renders: a test
//! reads its class from which closure ran.
//!
//! Upstream: symfony/framework-bundle Tests/ErrorHandler/ErrorRenderer/RuntimeModeErrorRendererSelectorTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Thrown, Value, php_array};
use php2rs_rustfony_framework_bundle::error_handler::select;
use rstest::rstest;
use symfony_dependency_injection::closure::Closure;
use symfony_error_handler::error_renderer::cli_error_renderer::CliErrorRenderer;
use symfony_error_handler::error_renderer::html_error_renderer::{Debug, HtmlErrorRenderer};
use symfony_http_kernel::services::ErrorRendererObject;

/// The renderer closures, which note the class they make.
type Ran = Arc<Mutex<Option<&'static str>>>;

#[rstest]
#[case::web_mode_with_debug(true, true, "HtmlErrorRenderer")]
#[case::web_mode_without_debug(true, false, "HtmlErrorRenderer")]
#[case::cli_mode_with_debug(false, true, "CliErrorRenderer")]
#[case::cli_mode_without_debug(false, false, "HtmlErrorRenderer")]
fn testSelect(#[case] is_web_mode: bool, #[case] debug: bool, #[case] expected_class: &str) {
    let ran = Ran::default();
    let factory = |class: &'static str, renderer: Value| {
        let ran = Arc::clone(&ran);
        Closure::object(move |_: &[Value]| {
            *ran.lock().unwrap_or_else(PoisonError::into_inner) = Some(class);
            Ok(renderer.clone())
        })
    };
    let html = factory(
        "HtmlErrorRenderer",
        ErrorRendererObject::html_value(
            "HtmlErrorRenderer",
            Arc::new(HtmlErrorRenderer::new(Debug::Bool(debug))),
        ),
    );
    let cli = factory(
        "CliErrorRenderer",
        ErrorRendererObject::value("CliErrorRenderer", Arc::new(CliErrorRenderer)),
    );

    let renderer = select(&php_array![is_web_mode, html, cli, debug]).expect("select");
    ErrorRendererObject::of(&renderer)
        .expect("an error renderer")
        .render(&Thrown::new("Error", "test", 0))
        .expect("render");

    let class = *ran.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(Some(expected_class), class);
}
