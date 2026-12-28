//! Port of PropertyMetadataTest.php.
//!
//! Upstream: symfony/validator Tests/Mapping/PropertyMetadataTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::mapping::member_metadata::MemberMetadata;
use php2rs_rustfony_validator::mapping::serialization::unserialize_member_metadata;

use crate::class_def::{
    declare_fixtures, entity, entity_74, entity_74_proxy, entity_with_hook, fixture,
};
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
fn testGetPropertyValueFromUninitializedPropertyShouldNotReturnNullIfMagicGetIsPresent()
-> TestResult {
    let entity = entity_74_proxy().value(&[])?;
    let metadata = MemberMetadata::property(&fixture("Entity_74_Proxy"), "uninitialized")?;
    let not_unset_metadata = MemberMetadata::property(&fixture("Entity_74_Proxy"), "notUnset")?;

    assert_eq!(not_unset_metadata.get_property_value(&entity)?, Value::Null);
    // assertEquals(42, ...): PHP passes __get()'s 42 through the property's
    // int type.
    assert_eq!(metadata.get_property_value(&entity)?, Value::Int(42));
    Ok(())
}

#[test]
fn testGetPropertyValueFromUninitializedPropertyShouldUseHookIfPresent() -> TestResult {
    let entity = entity_with_hook().new_object(&[])?;
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        &entity,
        "name",
        Value::string("FOOBAR"),
    )?;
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

#[test]
fn testGetPropertyValueFromRemovedProperty() -> TestResult {
    let entity = entity().value(&[Value::string("foobar")])?;

    // simulate out-of-sync metadata
    let metadata = r#"O:52:"Symfony\Component\Validator\Mapping\PropertyMetadata":3:{s:5:"class";s:65:"Symfony\Component\Validator\Tests\Fixtures\NestedAttribute\Entity";s:4:"name";s:7:"missing";s:8:"property";s:7:"missing";}"#;
    let metadata = unserialize_member_metadata(metadata.as_bytes())?;

    let result = metadata.get_property_value(&entity);
    assert!(matches!(result, Err(e) if e.class == Class::Validator));
    Ok(())
}
