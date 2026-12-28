//! Port of Symfony\Bundle\TwigBundle\Tests\DependencyInjection\ConfigurationTest.php.
//!
//! Upstream: symfony/twig-bundle Tests/DependencyInjection/ConfigurationTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_twig_bundle::dependency_injection::Configuration;
use symfony_config::Processor;

/// The tree's `docUrl()` asks Composer for the bundle's version: in
/// upstream's test run the bundle is the root package.
fn set_version() {
    symfony_config::composer::set_installed_versions([("symfony/twig-bundle", Some("8.1.9.0"))]);
}

/// `$processor->processConfiguration(new Configuration(), [$input])[$key]`.
fn processed(input: PhpArray, key: &str) -> Value {
    set_version();
    let config = Processor::new()
        .process_configuration(
            &Configuration::new(),
            &PhpArray::list([Value::Array(input)]),
        )
        .expect("processed");
    config.get(&Key::from(key)).cloned().expect("key")
}

#[test]
fn testDoNoDuplicateDefaultFormResources() {
    let input = php_array!["form_themes" => php_array!["form_div_layout.html.twig"]];

    assert_eq!(
        Value::Array(php_array!["form_div_layout.html.twig"]),
        processed(input, "form_themes")
    );
}

#[test]
fn testGlobalsAreNotNormalized() {
    let input = php_array!["globals" => php_array!["some-global" => true]];

    assert!(
        Value::Array(php_array!["some-global" => php_array!["value" => true]])
            .identical(&processed(input, "globals"))
    );
}

#[test]
fn testArrayKeysInGlobalsAreNotNormalized() {
    let input =
        php_array!["globals" => php_array!["global" => php_array!["some-key" => "some-value"]]];

    assert!(
        Value::Array(
            php_array!["global" => php_array!["value" => php_array!["some-key" => "some-value"]]]
        )
        .identical(&processed(input, "globals"))
    );
}

#[test]
fn testNullPathsAreConvertedToIterable() {
    let input = php_array!["paths" => Value::Null];

    assert!(Value::Array(PhpArray::new()).identical(&processed(input, "paths")));
}
