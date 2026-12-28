//! Port of ValidatorBuilderTest.php: each setter returns the builder.
//!
//! Upstream: symfony/validator Tests/ValidatorBuilderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value};
use php2rs_rustfony_validator::ValidatorBuilder;
use php2rs_rustfony_validator::constraint::Constraint;
use php2rs_rustfony_validator::constraint_validator_factory::{
    ConstraintValidatorFactoryInterface, ConstraintValidatorRef,
};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::mapping::MetadataRef;
use php2rs_rustfony_validator::mapping::factory::{
    BlackHoleMetadataFactory, MetadataFactoryInterface,
};
use php2rs_rustfony_validator::object_initializer_interface::ObjectInitializerInterface;
use php2rs_rustfony_validator::validator::ValidatorInterface;
use php2rs_rustfony_validator::validator::recursive_validator::RecursiveValidator;
use symfony_cache::ArrayAdapter;
use symfony_translation_contracts::TranslatorTrait;

use crate::common::TestResult;

/// `setUp()`.
fn builder() -> ValidatorBuilder {
    ValidatorBuilder::new()
}

/// `assertSame($this->builder, $returned)`.
fn assert_same(builder: *const ValidatorBuilder, returned: &ValidatorBuilder) {
    assert!(std::ptr::eq(builder, returned));
}

/// `createStub(ObjectInitializerInterface::class)`.
struct StubInitializer;

impl ObjectInitializerInterface for StubInitializer {
    fn initialize(&self, _object: &Object) -> Result<(), Error> {
        Ok(())
    }
}

/// `createStub(ConstraintValidatorFactoryInterface::class)`.
struct StubValidatorFactory;

impl ConstraintValidatorFactoryInterface for StubValidatorFactory {
    fn get_instance(&self, _constraint: &dyn Constraint) -> Result<ConstraintValidatorRef, Error> {
        Err(Error::new(Class::Logic, "stub"))
    }
}

#[test]
fn testAddObjectInitializer() {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(
        this,
        builder.add_object_initializer(Arc::new(StubInitializer)),
    );
}

#[test]
fn testAddObjectInitializers() {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.add_object_initializers([]));
}

#[test]
fn testAddXmlMapping() -> TestResult {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.add_xml_mapping("mapping")?);
    Ok(())
}

#[test]
fn testAddXmlMappings() -> TestResult {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.add_xml_mappings([])?);
    Ok(())
}

#[test]
fn testAddYamlMapping() -> TestResult {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.add_yaml_mapping("mapping")?);
    Ok(())
}

#[test]
fn testAddYamlMappings() -> TestResult {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.add_yaml_mappings([])?);
    Ok(())
}

#[test]
fn testAddMethodMapping() -> TestResult {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.add_method_mapping("mapping")?);
    Ok(())
}

#[test]
fn testAddMethodMappings() -> TestResult {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.add_method_mappings([])?);
    Ok(())
}

#[test]
fn testDisableAttributeMapping() {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.disable_attribute_mapping());
}

#[test]
fn testSetConstraintValidatorFactory() {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(
        this,
        builder.set_constraint_validator_factory(Arc::new(StubValidatorFactory)),
    );
}

#[test]
fn testSetTranslator() {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(
        this,
        builder.set_translator(Arc::new(TranslatorTrait::new())),
    );
}

#[test]
fn testSetTranslationDomain() {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.set_translation_domain(Some("TRANS_DOMAIN")));
}

#[test]
fn testDisableTranslation() {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.disable_translation());
}

#[test]
fn testEnablePropertyMetadataExistenceCheck() {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.enable_property_metadata_existence_check());
}

#[test]
fn testGetValidator() {
    let validator: Arc<RecursiveValidator> = builder().get_validator();
    let _: Arc<dyn ValidatorInterface> = validator;
}

#[test]
fn testSetMappingCache() -> TestResult {
    let mut builder = builder();
    let this = &raw const builder;
    // createStub(CacheItemPoolInterface::class)
    assert_same(
        this,
        builder.set_mapping_cache(Arc::new(ArrayAdapter::new()))?,
    );
    Ok(())
}

#[test]
fn testSetSharedMetadataKey() -> TestResult {
    let mut builder = builder();
    let this = &raw const builder;
    assert_same(this, builder.set_shared_metadata_key(Some("key"))?);
    Ok(())
}

/// `$builder->getValidator()->getMetadataFor(\stdClass::class)`.
fn std_class_metadata(builder: &mut ValidatorBuilder) -> Result<MetadataRef, Error> {
    builder
        .get_validator()
        .get_metadata_for(&Value::from("stdClass"))
}

#[test]
fn testValidatorsCreatedWithTheSameSharedMetadataKeyShareTheMetadataTheyLoad() -> TestResult {
    let key = "testValidatorsCreatedWithTheSameSharedMetadataKeyShareTheMetadataTheyLoad";
    let same = |a: &MetadataRef, b: &MetadataRef| std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b));

    let metadata = std_class_metadata(
        builder()
            .set_mapping_cache(Arc::new(ArrayAdapter::new()))?
            .set_shared_metadata_key(Some(key))?,
    )?;

    let other = std_class_metadata(builder().set_shared_metadata_key(Some(key))?)?;
    assert!(same(&metadata, &other));

    let other_key = format!("{key}2");
    let other = std_class_metadata(builder().set_shared_metadata_key(Some(&other_key))?)?;
    assert!(!same(&metadata, &other));

    let other = std_class_metadata(builder().set_mapping_cache(Arc::new(ArrayAdapter::new()))?)?;
    assert!(!same(&metadata, &other));
    Ok(())
}

#[test]
fn testSharedMetadataKeyCannotBeSetAfterACustomMetadataFactory() -> TestResult {
    let mut builder = builder();
    // createStub(MetadataFactoryInterface::class)
    builder.set_metadata_factory(Arc::new(BlackHoleMetadataFactory))?;

    let result = builder.set_shared_metadata_key(Some("key"));

    assert!(matches!(result, Err(ref error) if error.class == Class::Validator));
    Ok(())
}
