//! Port of Symfony\Component\DependencyInjection\Tests\Config\ContainerParametersResourceTest
//! and `ContainerParametersResourceCheckerTest`. Names and assertions are
//! PHPUnit's; `setUp()` is [`resource`]. `unserialize(serialize())` is
//! `from_serialized()` of the serialized properties.
//!
//! Upstream: symfony/dependency-injection Tests/Config/ContainerParametersResourceTest.php Tests/Config/ContainerParametersResourceCheckerTest.php

#![allow(non_snake_case)]

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_dependency_injection::Container;
use php2rs_rustfony_dependency_injection::config::{
    ContainerParametersResource, ContainerParametersResourceChecker,
};
use php2rs_rustfony_dependency_injection::container_interface::ContainerInterface;
use symfony_config::config_cache::ResourceCheckerInterface;
use symfony_config::resource::ResourceInterface;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn resource() -> ContainerParametersResource {
    ContainerParametersResource::new(php_array![
        "locales" => php_array!["fr", "en"],
        "default_locale" => "fr",
    ])
}

#[test]
fn testToString() {
    assert_eq!(
        b"container_parameters_f2f012423c221eddf6c9a6305f965327".to_vec(),
        resource().to_string()
    );
}

#[test]
fn testSerializeUnserialize() -> TestResult {
    let resource = resource();
    let unserialized = ContainerParametersResource::from_serialized(&resource.serialize()?)?;

    assert_eq!(resource, unserialized);
    Ok(())
}

#[test]
fn testGetParameters() {
    assert!(
        Value::Array(php_array![
            "locales" => php_array!["fr", "en"],
            "default_locale" => "fr",
        ])
        .identical(&Value::Array(resource().get_parameters().clone()))
    );
}

#[test]
fn testSupports() {
    let checker = ContainerParametersResourceChecker::new(Container::new(None));

    assert!(checker.supports(&resource()));
}

#[test]
fn testIsFresh() -> TestResult {
    type Configure =
        fn(&dyn ContainerInterface) -> php2rs_rustfony_dependency_injection::Result<()>;
    let cases: [(&str, Configure, bool); 3] = [
        ("not fresh on missing parameter", |_| Ok(()), false),
        (
            "not fresh on different value",
            |c| c.set_parameter("locales", Value::Array(php_array!["nl", "es"])),
            false,
        ),
        (
            "fresh on every identical parameters",
            |c| {
                c.set_parameter("locales", Value::Array(php_array!["fr", "en"]))?;
                c.set_parameter("default_locale", Value::from("fr"))
            },
            true,
        ),
    ];
    for (name, configure, expected) in cases {
        let container = Container::new(None);
        configure(&*container)?;
        let checker = ContainerParametersResourceChecker::new(container);

        assert_eq!(
            expected,
            checker.is_fresh(
                &resource(),
                php2rs_compatibility_tools::value::clock::time()
            )?,
            "{name}"
        );
    }
    Ok(())
}
