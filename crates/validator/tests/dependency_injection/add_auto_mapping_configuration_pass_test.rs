//! Port of Symfony\Component\Validator\Tests\DependencyInjection\AddAutoMappingConfigurationPassTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Tests/DependencyInjection/AddAutoMappingConfigurationPassTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_validator::dependency_injection::AddAutoMappingConfigurationPass;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::CompilerPassInterface;

const VALIDATOR_BUILDER: &str = "Symfony\\Component\\Validator\\ValidatorBuilder";
const PROPERTY_INFO_LOADER_ENTITY: &str =
    "Symfony\\Component\\Validator\\Tests\\Fixtures\\PropertyInfoLoaderEntity";

#[test]
fn testNoConfigParameter() {
    let mut container = ContainerBuilder::new();
    AddAutoMappingConfigurationPass::new()
        .process(&mut container)
        .expect("process");
    assert_eq!(1, container.get_definitions().len());
}

#[test]
fn testNoValidatorBuilder() {
    let mut container = ContainerBuilder::new();
    AddAutoMappingConfigurationPass::new()
        .process(&mut container)
        .expect("process");
    assert_eq!(1, container.get_definitions().len());
}

/// `testProcess($namespace, $services, $expectedRegexp)`.
#[expect(clippy::expect_used, reason = "a failure fails the test")]
fn process(namespace: &str, services: &[&str], expected_regexp: &str) {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter(
            "validator.auto_mapping",
            php_array![
                "App\\" => php_array!["services" => PhpArray::new()],
                namespace => php_array![
                    "services" => PhpArray::list(services.iter().map(|s| Value::from(*s))),
                ],
            ],
        )
        .expect("setParameter");

    container
        .register("validator.builder", Some(VALIDATOR_BUILDER))
        .expect("register");
    for service in services {
        container
            .register(service, None)
            .expect("register")
            .add_tag("validator.auto_mapper", PhpArray::new());
    }

    AddAutoMappingConfigurationPass::new()
        .process(&mut container)
        .expect("process");

    for service in services {
        let regexp = container
            .get_definition(service)
            .expect("the service")
            .argument("$classValidatorRegexp")
            .expect("$classValidatorRegexp");
        assert_eq!(Value::from(expected_regexp), regexp);
    }
    assert_eq!(
        services.len(),
        container
            .get_definition("validator.builder")
            .expect("validator.builder")
            .method_calls()
            .len()
    );
}

/// `mappingProvider()`.
const MAPPING_PROVIDER: &[(&str, &[&str], &str)] = &[
    ("Foo\\", &["foo", "baz"], "{^App\\\\|^Foo\\\\}"),
    (
        PROPERTY_INFO_LOADER_ENTITY,
        &["class"],
        "{^App\\\\|^Symfony\\\\Component\\\\Validator\\\\Tests\\\\Fixtures\\\\PropertyInfoLoaderEntity$}",
    ),
    (
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\",
        &["trailing_antislash"],
        "{^App\\\\|^Symfony\\\\Component\\\\Validator\\\\Tests\\\\Fixtures\\\\}",
    ),
    (
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\*",
        &["trailing_star"],
        "{^App\\\\|^Symfony\\\\Component\\\\Validator\\\\Tests\\\\Fixtures\\\\[^\\\\]*?$}",
    ),
    (
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\**",
        &["trailing_double_star"],
        "{^App\\\\|^Symfony\\\\Component\\\\Validator\\\\Tests\\\\Fixtures\\\\.*?$}",
    ),
];

#[test]
fn testProcess() {
    for (namespace, services, expected_regexp) in MAPPING_PROVIDER {
        process(namespace, services, expected_regexp);
    }
}

#[test]
fn testDoNotMapAllClassesWhenConfigIsEmpty() {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("validator.auto_mapping", PhpArray::new())
        .expect("setParameter");

    container
        .register("validator.builder", Some(VALIDATOR_BUILDER))
        .expect("register");
    container
        .register("loader", None)
        .expect("register")
        .add_tag("validator.auto_mapper", PhpArray::new());

    AddAutoMappingConfigurationPass::new()
        .process(&mut container)
        .expect("process");

    let regexp = container
        .get_definition("loader")
        .expect("loader")
        .arguments()
        .get(&Key::from("$classValidatorRegexp"))
        .cloned()
        .unwrap_or(Value::Null);
    assert!(regexp.is_null());
}
