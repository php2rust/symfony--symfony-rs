//! Upstream: symfony/object-mapper Tests/Metadata/ReflectionClassMetadataFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{ClassMetadata, ClassMetadataFactoryInterface};

use super::{class_factory, without_constructor};
use crate::declared::{case, fixture};
use crate::object_mapper_test::{assert_same, fx, s};

const VIEW: &str = "ClassMap\\CostRequestWithSourceAndAutoMappedView";

fn parameter<'a>(
    metadata: &'a ClassMetadata,
    name: &str,
) -> &'a php2rs_rustfony_object_mapper::metadata::ConstructorParameterMetadata {
    let found = metadata
        .constructor_parameters
        .iter()
        .find(|(parameter, _)| parameter == name);
    &found.expect("a parameter").1
}

#[test]
fn testMetadataIsReadFromTheTargetWhenTheSourceCarriesNone() -> Result<()> {
    let metadata = class_factory().create(
        &fx("ClassMap\\Cost", &[Value::Int(1), Value::Int(2)]),
        &fx(VIEW, &[]),
    )?;

    assert!(metadata.read_metadata_from_target);
    assert_eq!(0, metadata.class_mappings.len());
    assert_eq!(1, metadata.class_mappings_from_target.len());
    assert_eq!(
        Some(fixture("ClassMap\\Cost")),
        metadata.class_mappings_from_target[0].source
    );
    assert!(!metadata.has_constructor);
    assert_eq!(0, metadata.constructor_parameters.len());
    assert_eq!(0, metadata.required_constructor_parameters);
    Ok(())
}

#[test]
fn testMetadataIsReadFromTheSourceWhenItCarriesAClassLevelMap() -> Result<()> {
    let dto = "PrivateParentProperty\\ChildEntityDto";
    let metadata = class_factory().create(
        &fx(
            "PrivateParentProperty\\ChildEntity",
            &[Value::Int(1), s("foo")],
        ),
        &without_constructor(dto),
    )?;

    assert!(!metadata.read_metadata_from_target);
    assert_eq!(1, metadata.class_mappings.len());
    assert_eq!(Some(fixture(dto)), metadata.class_mappings[0].target);
    assert_eq!(0, metadata.class_mappings_from_target.len());
    assert!(metadata.has_constructor);
    let names: Vec<&str> = metadata
        .constructor_parameters
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(["id", "name"], *names);
    assert!(parameter(&metadata, "id").has_default);
    assert!(parameter(&metadata, "id").default.is_null());
    assert_eq!(0, metadata.required_constructor_parameters);
    Ok(())
}

#[test]
fn testRequiredConstructorParameterWithoutDefault() -> Result<()> {
    let metadata = class_factory().create(
        &fx("ConditionalConstructorArgument\\InputSource", &[]),
        &without_constructor("ConditionalConstructorArgument\\ConstructorTarget"),
    )?;

    assert!(!parameter(&metadata, "name").has_default);
    assert_eq!(1, metadata.required_constructor_parameters);
    assert!(!parameter(&metadata, "name").read_only);
    Ok(())
}

#[test]
fn testObjectsCreatedByDefaultValuesAreNotPartOfTheMetadata() -> Result<()> {
    let order = fx("NewInInitializer\\Order", &[s("order")]);
    let metadata = class_factory().create(&fx("NewInInitializer\\OrderInput", &[]), &order)?;

    for name in ["options", "history"] {
        assert!(parameter(&metadata, name).default_creates_object, "{name}");
        assert!(parameter(&metadata, name).default.is_null(), "{name}");
    }
    let status = parameter(&metadata, "status");
    assert!(!status.default_creates_object);
    assert_same(
        &case("NewInInitializer\\OrderStatus", "Pending"),
        &status.default,
    );
    Ok(())
}

#[test]
fn testMetadataIsCachedPerSourceAndTargetClass() -> Result<()> {
    let factory = class_factory();
    let cost = |a: i64, b: i64| fx("ClassMap\\Cost", &[Value::Int(a), Value::Int(b)]);

    let first = factory.create(&cost(1, 2), &fx(VIEW, &[]))?;
    let second = factory.create(&cost(3, 4), &fx(VIEW, &[]))?;

    assert!(Arc::ptr_eq(&first, &second));
    Ok(())
}
