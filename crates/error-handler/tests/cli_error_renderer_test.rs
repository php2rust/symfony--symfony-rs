//! Port of Symfony\Component\ErrorHandler\Tests\ErrorRenderer\CliErrorRendererTest.php.
//!
//! Upstream: symfony/error-handler Tests/ErrorRenderer/CliErrorRendererTest.php

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_rustfony_error_handler::error_renderer::cli_error_renderer::CliErrorRenderer;
use rstest::rstest;
use symfony_console::env::set_server;

const BINARY_NAME: &str = "SYMFONY_CLI_BINARY_NAME";

fn output(exception: &Thrown) -> String {
    let rendered = CliErrorRenderer.render(exception).unwrap();
    String::from_utf8(rendered.get_as_string().as_bytes().to_vec()).unwrap()
}

#[rstest]
#[case(None, "composer")]
#[case(Some(""), "composer")]
#[case(Some("symfony"), "symfony composer")]
#[case(Some("symfony-local"), "symfony-local composer")]
#[case(Some("0"), "0 composer")]
fn testComposerHintsUseSymfonyCli(#[case] binary_name: Option<&str>, #[case] prefix: &str) {
    set_server(BINARY_NAME, binary_name);

    let message = "Try running \"composer require acme/package\". Already suggested \"symfony composer require acme/ready\".";
    let previous_message = "Try running \"composer require acme/previous\".";
    let mut exception = Thrown::new("RuntimeException", message, 0);
    exception.previous = Some(Box::new(Thrown::new("Error", previous_message, 0)));
    let rendered = CliErrorRenderer.render(&exception).unwrap();
    let output = output(&exception);

    assert!(
        output.contains(&format!("Try running \"{prefix} require acme/package\".")),
        "{output}"
    );
    assert!(output.contains(&format!("Try running \"{prefix} require acme/previous\".")));
    assert!(output.contains("\"symfony composer require acme/ready\""));
    assert!(!output.contains("symfony symfony composer"));
    assert_eq!(message.as_bytes(), rendered.get_message().as_bytes());
    let previous = rendered.get_previous().unwrap();
    assert_eq!(
        previous_message.as_bytes(),
        previous.get_message().as_bytes()
    );
}

#[test]
fn testComposerHintsOnlyChangeExceptionMessages() {
    set_server(BINARY_NAME, Some("symfony"));
    let exception = Thrown::new(
        "RuntimeException@anonymous",
        "Try running \"composer require acme/message\".",
        0,
    )
    .with_property(
        "details",
        Value::from("Try running \"composer require acme/property\"."),
    );
    let output = output(&exception);

    assert!(output.contains("Try running \"symfony composer require acme/message\"."));
    assert!(output.contains("Try running \"composer require acme/property\"."));
}

#[rstest]
#[case(None)]
#[case(Some("symfony"))]
fn testComposerHintsKeepAnonymousClassNamesNormalized(#[case] binary_name: Option<&str>) {
    set_server(BINARY_NAME, binary_name);

    symfony_var_dumper::reflection::register_class(
        "Exception@anonymous\0/app/src/a.php:12$0",
        b"/app/src/a.php",
        12,
    );
    let exception = Thrown::new(
        "RuntimeException",
        "Cannot use \"Exception@anonymous\0/app/src/a.php:12$0\". Try running \"composer require acme/package\".",
        0,
    );
    let prefix = if binary_name.is_some() {
        "symfony composer"
    } else {
        "composer"
    };

    let output = output(&exception);
    assert!(
        output.contains(&format!(
            "Cannot use \"Exception@anonymous\". Try running \"{prefix} require acme/package\"."
        )),
        "{output}"
    );
}
