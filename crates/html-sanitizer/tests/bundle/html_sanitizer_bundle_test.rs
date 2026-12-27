//! Port of HtmlSanitizerBundleTest.php.
//!
//! Upstream: symfony/html-sanitizer Tests/HtmlSanitizerBundleTest.php

use std::sync::Arc;

use php_value::php_array;
use symfony_bundle_test::{TestKernel, assert_instance_of, get, public_aliases, registry};
use symfony_html_sanitizer::bundle::HtmlSanitizerBundle;
use symfony_html_sanitizer::bundle::services::{
    HTML_SANITIZER, HtmlSanitizerObject, register_classes,
};

#[test]
fn testSanitizersAreRegistered() {
    let kernel = TestKernel::new(
        "Symfony\\Component\\HtmlSanitizer\\Tests\\TestHtmlSanitizerKernel",
        &registry(register_classes),
        || [Arc::new(HtmlSanitizerBundle::bundle()) as _],
    )
    .with_configuration(|container| {
        container.extension(
            "html_sanitizer",
            php_array!["sanitizers" => php_array![
                "custom" => php_array!["default_action" => "block"],
            ]],
            false,
        )?;
        public_aliases(
            container,
            &[
                ("test.html_sanitizer", "html_sanitizer"),
                (
                    "test.html_sanitizer.custom",
                    "html_sanitizer.sanitizer.custom",
                ),
            ],
        )
    })
    .boot();

    for (id, expected, input) in [
        (
            "test.html_sanitizer",
            "<div>Hello</div>",
            "<div onclick=\"alert(1)\">Hello</div>",
        ),
        ("test.html_sanitizer.custom", "Hello", "<div>Hello</div>"),
    ] {
        let sanitizer = get(&kernel, id);
        assert_instance_of(HTML_SANITIZER, &sanitizer);
        let object = sanitizer.as_object().unwrap();
        let sanitizer: &HtmlSanitizerObject = object.downcast_ref().unwrap();
        assert_eq!(expected, sanitizer.0.sanitize(input));
    }
}
