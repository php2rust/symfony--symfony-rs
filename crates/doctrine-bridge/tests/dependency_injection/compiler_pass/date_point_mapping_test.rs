//! Port of Symfony\Bridge\Doctrine\Tests\DependencyInjection\CompilerPass\DatePointMappingTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/DependencyInjection/CompilerPass/DatePointMappingTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_doctrine_bridge::dependency_injection::compiler_pass::RegisterDatePointTypePass;
use php2rust_doctrine_orm::mapping::typed_field_mapper::DefaultTypedFieldMapper;
use symfony_dependency_injection::Definition;
use symfony_dependency_injection::compiler::CompilerPassInterface;

use super::register_date_point_type_pass_test::{create_container, typed_field_mappers};
use crate::doctrine_test_helper::{
    FIXTURES, create_test_configuration, create_test_entity_manager,
};

#[test]
fn testDatePointTypeMapper() {
    let config = create_test_configuration();

    let mut container = create_container(PhpArray::new());
    let definition = Definition::default();
    container
        .set_definition("doctrine.orm.default_configuration", definition.clone())
        .unwrap();

    RegisterDatePointTypePass::new()
        .process(&mut container)
        .unwrap();

    for mapper in typed_field_mappers(&definition) {
        let types = Definition::from_value(&mapper)
            .unwrap()
            .argument(0)
            .unwrap();
        let types = types
            .as_array()
            .unwrap()
            .iter()
            .map(|(class, ty)| {
                (
                    String::from_utf8_lossy(&class.bytes()).into_owned(),
                    ty.to_php_string().unwrap().to_string(),
                )
            })
            .collect();
        config.set_typed_field_mapper(Some(Arc::new(DefaultTypedFieldMapper::new(types))));
    }

    let em = create_test_entity_manager(Some(config));
    let metadata = em
        .get_class_metadata(&format!("{FIXTURES}DatePointEntity"))
        .unwrap();

    assert!(metadata.read().has_field("activityDate"));
    assert_eq!(
        Value::from("date_point"),
        Value::from(
            metadata
                .read()
                .get_field_mapping("activityDate")
                .unwrap()
                .r#type
                .as_str()
        )
    );
}
