//! Port of ValidatorBuilderTest.php: each setter returns the builder.
//!
//! `testSetMappingCache` is pending: the metadata factory has no PSR-6
//! cache yet, so the builder has no `setMappingCache()`.
//!
//! Upstream: symfony/validator Tests/ValidatorBuilderTest.php

use std::sync::Arc;

use php_value::Object;
use symfony_cache::ArrayAdapter;
use symfony_translation_contracts::TranslatorTrait;
use symfony_validator::ValidatorBuilder;
use symfony_validator::constraint::Constraint;
use symfony_validator::constraint_validator_factory::{
    ConstraintValidatorFactoryInterface, ConstraintValidatorRef,
};
use symfony_validator::exception::{Class, Error};
use symfony_validator::object_initializer_interface::ObjectInitializerInterface;
use symfony_validator::validator::ValidatorInterface;
use symfony_validator::validator::recursive_validator::RecursiveValidator;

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
