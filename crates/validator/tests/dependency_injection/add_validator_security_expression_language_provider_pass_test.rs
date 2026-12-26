//! Port of Symfony\Component\Validator\Tests\DependencyInjection\AddValidatorSecurityExpressionLanguageProviderPassTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Tests/DependencyInjection/AddValidatorSecurityExpressionLanguageProviderPassTest.php

use php_value::compare::loose_equals;
use php_value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};
use symfony_validator::dependency_injection::AddValidatorSecurityExpressionLanguageProviderPass;

/// A container with `ids` as `stdClass` services, after the pass.
#[expect(clippy::unwrap_used, reason = "a failure fails the test")]
fn processed(ids: &[&str]) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    for id in ids {
        container
            .set_definition(id, Definition::new(Some("stdClass"), PhpArray::new()))
            .unwrap();
    }

    AddValidatorSecurityExpressionLanguageProviderPass
        .process(&mut container)
        .unwrap();
    container
}

#[expect(clippy::unwrap_used, reason = "a failure fails the test")]
fn method_calls(container: &ContainerBuilder) -> PhpArray {
    container
        .get_definition("validator.expression_language")
        .unwrap()
        .method_calls()
}

#[test]
fn testProviderIsRegisteredWhenBothServicesExist() {
    let container = processed(&[
        "validator.expression_language",
        "security.expression_language_provider",
    ]);

    let expected = PhpArray::list([Value::Array(PhpArray::list([
        Value::from("registerProvider"),
        Value::Array(PhpArray::list([Value::from(Reference::new(
            "security.expression_language_provider",
        ))])),
    ]))]);
    let calls = method_calls(&container);
    assert!(
        loose_equals(&Value::Array(expected), &Value::Array(calls.clone())),
        "{calls:?}"
    );
}

#[test]
fn testNothingIsRegisteredWithoutSecurity() {
    let container = processed(&["validator.expression_language"]);

    assert_eq!(method_calls(&container), PhpArray::new());
}

#[test]
fn testNothingIsRegisteredWithoutValidator() {
    let container = processed(&["security.expression_language_provider"]);

    assert!(!container.has_definition("validator.expression_language"));
}
