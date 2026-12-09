//! Port of PropertyMetadataTest.php.
//!
//! Upstream: symfony/validator Tests/Mapping/PropertyMetadataTest.php

use php_value::Value;
use symfony_validator::exception::Class;
use symfony_validator::mapping::member_metadata::MemberMetadata;

use crate::class_def::{declare_fixtures, entity, entity_74, entity_with_hook, fixture};
use crate::common::TestResult;

fn class_name() -> String {
    fixture("NestedAttribute\\Entity")
}

#[test]
fn testInvalidPropertyName() {
    declare_fixtures();
    let result = MemberMetadata::property(&class_name(), "foobar");
    assert!(matches!(result, Err(e) if e.class == Class::Validator));
}

#[test]
fn testGetPropertyValueFromPrivateProperty() -> TestResult {
    let entity = entity().value(&[Value::string("foobar")])?;
    let metadata = MemberMetadata::property(&class_name(), "internal")?;

    assert_eq!(
        metadata.get_property_value(&entity)?,
        Value::string("foobar")
    );
    Ok(())
}

#[test]
fn testGetPropertyValueFromOverriddenPrivateProperty() -> TestResult {
    let entity = entity().value(&[Value::string("foobar")])?;
    let metadata = MemberMetadata::property(&fixture("NestedAttribute\\EntityParent"), "data")?;

    let Value::Object(object) = &entity else {
        return Err("an object".into());
    };
    assert!(metadata.is_public(object.class())?);
    assert_eq!(
        metadata.get_property_value(&entity)?,
        Value::string("Overridden data")
    );
    Ok(())
}

#[test]
fn testGetPropertyValueFromUninitializedProperty() -> TestResult {
    let entity = entity_74().value(&[])?;
    let metadata = MemberMetadata::property(&fixture("Entity_74"), "uninitialized")?;

    assert_eq!(metadata.get_property_value(&entity)?, Value::Null);
    Ok(())
}

#[test]
fn testGetPropertyValueFromUninitializedPropertyShouldUseHookIfPresent() -> TestResult {
    let entity = entity_with_hook().new_object(&[])?;
    php_value::reflection::engine::write_property(&entity, "name", Value::string("FOOBAR"))?;
    let metadata = MemberMetadata::property(&fixture("EntityWithHook"), "withHook")?;

    assert_eq!(
        metadata.get_property_value(&Value::Object(entity))?,
        Value::string("foobar")
    );
    Ok(())
}

#[test]
fn testGetPropertyValueFromUninitializedPropertyShouldReturnNullIfHookFails() -> TestResult {
    let entity = entity_with_hook().value(&[])?;
    // $withHook uses $entity->name but it's not initialized
    let metadata = MemberMetadata::property(&fixture("EntityWithHook"), "withHook")?;

    assert_eq!(metadata.get_property_value(&entity)?, Value::Null);
    Ok(())
}

#[test]
fn testGetPropertyValueFromUninitializedPropertyWithHookReferencingItself() -> TestResult {
    let entity = entity_with_hook().value(&[])?;
    let metadata = MemberMetadata::property(&fixture("EntityWithHook"), "withHookOnSelf")?;

    assert_eq!(metadata.get_property_value(&entity)?, Value::Null);
    Ok(())
}
