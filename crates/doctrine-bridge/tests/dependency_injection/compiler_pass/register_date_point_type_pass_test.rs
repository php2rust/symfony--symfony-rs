//! Port of Symfony\Bridge\Doctrine\Tests\DependencyInjection\CompilerPass\RegisterDatePointTypePassTest.
//!
//! `class_exists()` is true for `DatePoint` and the ORM's typed field
//! mappers in the upstream test run: the container's class registry
//! declares these classes here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Tests/DependencyInjection/CompilerPass/RegisterDatePointTypePassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_bridge::dependency_injection::compiler_pass::RegisterDatePointTypePass;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const DATE_POINT: &str = "Symfony\\Component\\Clock\\DatePoint";
const DEFAULT_TYPED_FIELD_MAPPER: &str = "Doctrine\\ORM\\Mapping\\DefaultTypedFieldMapper";
const CHAIN_TYPED_FIELD_MAPPER: &str = "Doctrine\\ORM\\Mapping\\ChainTypedFieldMapper";

/// `new ContainerBuilder()` with the type parameter.
pub(super) fn create_container(types: PhpArray) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    let mut classes = ClassRegistry::new();
    for class in [
        DATE_POINT,
        DEFAULT_TYPED_FIELD_MAPPER,
        CHAIN_TYPED_FIELD_MAPPER,
    ] {
        classes.add_class(ClassMetadata::class(class));
    }
    container.set_class_registry(Arc::new(classes));
    container
        .set_parameter("doctrine.dbal.connection_factory.types", Value::from(types))
        .unwrap();
    container
}

/// The argument of each `setTypedFieldMapper` call of `definition`.
pub(super) fn typed_field_mappers(definition: &Definition) -> Vec<Value> {
    definition
        .method_calls()
        .values()
        .filter_map(|call| {
            let call: Vec<&Value> = call.as_array()?.values().collect();
            call[0]
                .identical(&Value::from("setTypedFieldMapper"))
                .then(|| call[1].as_array()?.values().next().cloned())?
        })
        .collect()
}

/// The definition behind `value` is the mapper of `DatePoint` properties.
fn assert_default_mapper(value: &Value) {
    let mapper = Definition::from_value(value).unwrap();
    assert_eq!(
        (
            Some(DEFAULT_TYPED_FIELD_MAPPER),
            php_array![php_array![DATE_POINT => "date_point"]]
        ),
        (mapper.class().as_deref(), mapper.arguments())
    );
}

#[test]
fn testRegistered() {
    let mut container = create_container(php_array!["foo" => "bar"]);
    RegisterDatePointTypePass::new()
        .process(&mut container)
        .unwrap();

    let expected = Value::from(php_array![
        "foo" => "bar",
        "date_point" => php_array!["class" => "Symfony\\Bridge\\Doctrine\\Types\\DatePointType"],
        "day_point" => php_array!["class" => "Symfony\\Bridge\\Doctrine\\Types\\DayPointType"],
        "time_point" => php_array!["class" => "Symfony\\Bridge\\Doctrine\\Types\\TimePointType"],
    ]);
    assert_eq!(
        expected,
        container
            .get_parameter("doctrine.dbal.connection_factory.types")
            .unwrap()
    );
}

#[test]
fn testTypedFieldMapperIsRegistered() {
    let mut container = create_container(PhpArray::new());
    let definition = Definition::default();
    container
        .set_definition("doctrine.orm.default_configuration", definition.clone())
        .unwrap();

    RegisterDatePointTypePass::new()
        .process(&mut container)
        .unwrap();

    let mappers = typed_field_mappers(&definition);
    assert_eq!(1, mappers.len());
    assert_default_mapper(&mappers[0]);
}

#[test]
fn testAMapperConfiguredByTheApplicationIsChainedFirst() {
    let mut container = create_container(PhpArray::new());
    let definition = Definition::default();
    let user_mapper = Value::from(Reference::new("app.typed_field_mapper"));
    definition
        .add_method_call(
            "setTypedFieldMapper",
            PhpArray::list([user_mapper.clone()]),
            false,
        )
        .unwrap();
    container
        .set_definition("doctrine.orm.default_configuration", definition.clone())
        .unwrap();

    RegisterDatePointTypePass::new()
        .process(&mut container)
        .unwrap();

    let mappers = typed_field_mappers(&definition);
    assert_eq!(1, mappers.len());
    let chain = Definition::from_value(&mappers[0]).unwrap();
    assert_eq!(Some(CHAIN_TYPED_FIELD_MAPPER), chain.class().as_deref());
    assert!(chain.argument(0).unwrap().identical(&user_mapper));
    assert_default_mapper(&chain.argument(1).unwrap());
}

#[test]
fn testEveryEntityManagerConfigurationIsCovered() {
    let mut container = create_container(PhpArray::new());
    let [default, other, unrelated] = [
        "doctrine.orm.default_configuration",
        "doctrine.orm.other_configuration",
        "doctrine.orm.proxy_cache_warmer",
    ]
    .map(|id| {
        let definition = Definition::default();
        container.set_definition(id, definition.clone()).unwrap();
        definition
    });

    RegisterDatePointTypePass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        (1, 1),
        (
            typed_field_mappers(&default).len(),
            typed_field_mappers(&other).len()
        )
    );
    assert_eq!(PhpArray::new(), unrelated.method_calls());
}
