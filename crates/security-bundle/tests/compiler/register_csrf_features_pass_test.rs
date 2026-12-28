//! Port of `Tests/DependencyInjection/Compiler/RegisterCsrfFeaturesPassTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/RegisterCsrfFeaturesPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::compiler::RegisterCsrfFeaturesPass;
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Parameter, Reference};

/// The services with a button, and the argument of its attributes.
const BUTTONS: [(&str, i64); 3] = [
    ("twig.extension.logout_url", 1),
    ("twig.extension.security", 2),
    ("data_collector.security", 9),
];

/// `createContainer()`.
fn create_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    let field_attributes = php_array!["data-controller" => "csrf-protection"];
    for ((id, position), class) in BUTTONS.into_iter().zip([
        "Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension",
        "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension",
        "Symfony\\Bundle\\SecurityBundle\\DataCollector\\SecurityDataCollector",
    ]) {
        let mut arguments = PhpArray::new();
        for index in 0..position {
            arguments.insert(index, Value::Null);
        }
        if id == "twig.extension.logout_url" {
            arguments.insert(
                0,
                Value::from(Reference::new("security.logout_url_generator")),
            );
        }
        arguments.insert(position, Value::Array(field_attributes.clone()));
        container
            .register(id, Some(class))
            .unwrap()
            .set_arguments(arguments);
    }
    container
}

fn button_argument(container: &ContainerBuilder, id: &str, position: i64) -> Value {
    container
        .get_definition(id)
        .unwrap()
        .argument(position)
        .unwrap()
}

#[test]
fn testTheButtonsOfTheTwigExtensionsGetTheCsrfFieldAttributesOfForms() {
    let mut container = create_container();
    container
        .set_parameter(
            "form.type_extension.csrf.field_attr",
            php_array!["data-csrf" => "on"],
        )
        .unwrap();

    RegisterCsrfFeaturesPass::new()
        .process(&mut container)
        .unwrap();

    for (id, position) in BUTTONS {
        assert_eq!(
            Parameter::from_value(&button_argument(&container, id, position))
                .unwrap()
                .id(),
            "form.type_extension.csrf.field_attr"
        );
    }
}

#[test]
fn testTheButtonsOfTheTwigExtensionsKeepTheirCsrfFieldAttributesWithoutFormCsrfProtection() {
    let mut container = create_container();

    RegisterCsrfFeaturesPass::new()
        .process(&mut container)
        .unwrap();

    for (id, position) in BUTTONS {
        assert_eq!(
            button_argument(&container, id, position),
            Value::Array(php_array!["data-controller" => "csrf-protection"])
        );
    }
}
