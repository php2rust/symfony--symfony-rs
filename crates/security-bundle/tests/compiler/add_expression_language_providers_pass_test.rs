//! Port of Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler\AddExpressionLanguageProvidersPassTest.php.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/AddExpressionLanguageProvidersPassTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_security_bundle::dependency_injection::compiler::AddExpressionLanguageProvidersPass;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

/// The container with the pass and a tagged provider.
fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .add_compiler_pass(
            Pass::new(AddExpressionLanguageProvidersPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();

    let definition = Definition::new(Some("stdClass"), PhpArray::new());
    definition.add_tag("security.expression_language_provider", PhpArray::new());
    container
        .set_definition(
            "some_security_provider",
            definition.set_public(true).clone(),
        )
        .unwrap();
    container
}

/// `$calls` has one `registerProvider` call with the provider.
fn assert_one_register_provider_call(definition: &Definition) {
    let calls = definition.method_calls();
    assert_eq!(1, calls.len());
    let call = calls.get(&Key::Int(0)).and_then(Value::as_array).unwrap();
    assert_eq!(
        Some(&Value::from("registerProvider")),
        call.get(&Key::Int(0))
    );
    let argument = call
        .get(&Key::Int(1))
        .and_then(Value::as_array)
        .and_then(|a| a.get(&Key::Int(0)))
        .unwrap();
    assert_eq!(
        Some(&Reference::new("some_security_provider")),
        Reference::from_value(argument)
    );
}

#[test]
fn testProcessForSecurity() {
    let mut container = container();
    container
        .register("security.expression_language", Some("stdClass"))
        .unwrap()
        .set_public(true);
    container.compile(false).unwrap();

    assert_one_register_provider_call(
        &container
            .get_definition("security.expression_language")
            .unwrap(),
    );
}

#[test]
fn testProcessForSecurityAlias() {
    let mut container = container();
    container
        .register("my_security.expression_language", Some("stdClass"))
        .unwrap()
        .set_public(true);
    container
        .set_alias(
            "security.expression_language",
            "my_security.expression_language",
        )
        .unwrap();
    container.compile(false).unwrap();

    assert_one_register_provider_call(
        &container
            .get_definition("my_security.expression_language")
            .unwrap(),
    );
}
