//! Port of Extension/Validator/ValidatorExtensionTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/ValidatorExtensionTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::extension::validator::constraints::Form;
use php2rs_rustfony_form::extension::validator::validator_extension::{
    FORM_CLASS, validator_extension,
};
use php2rs_rustfony_form::extension::validator::validator_type_guesser::ValidatorTypeGuesser;
use php2rs_rustfony_form::form_extension_interface::FormExtensionInterface;
use symfony_http_foundation::uploaded_file;
use symfony_validator::constraints::Common;
use symfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::mapping::{CascadingStrategy, MetadataInterface, TraversalStrategy};
use symfony_validator::validation;
use symfony_validator::validator::recursive_validator::RecursiveValidator;

use crate::fixtures::fake_metadata_factory::FakeMetadataFactory;

type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

/// `new ClassMetadata(Form::class)` in a `FakeMetadataFactory`, and a
/// validator over it.
fn set_up(metadata: ClassMetadata) -> Result<(Arc<SharedClassMetadata>, Arc<RecursiveValidator>)> {
    let metadata = SharedClassMetadata::new(metadata);
    let metadata_factory = FakeMetadataFactory::default();
    metadata_factory.add_metadata(&metadata);
    let metadata_factory: Arc<dyn MetadataFactoryInterface> = Arc::new(metadata_factory);

    let mut builder = validation::create_validator_builder();
    builder.set_metadata_factory(metadata_factory)?;
    Ok((metadata, builder.get_validator()))
}

/// `assertInstanceOf(ValidatorTypeGuesser::class, $extension->loadTypeGuesser())`.
fn assert_type_guesser(extension: &dyn FormExtensionInterface) -> Result {
    let guesser = extension.get_type_guesser()?;
    assert!(guesser.is_some_and(|guesser| guesser.as_any().is::<ValidatorTypeGuesser>()));
    Ok(())
}

#[test]
fn test2Dot5ValidationApi() -> Result {
    let (metadata, validator) = set_up(ClassMetadata::new(FORM_CLASS))?;

    let extension = validator_extension(validator, None, None, None)?;

    assert_type_guesser(&extension)?;

    let metadata = metadata.read();
    let constraints = metadata.get_constraints();
    assert_eq!(1, constraints.len());
    assert!(constraints[0].downcast_ref::<Form>().is_some());

    assert_eq!(CascadingStrategy::None, metadata.get_cascading_strategy());
    assert_eq!(TraversalStrategy::NONE, metadata.get_traversal_strategy());
    assert_eq!(0, metadata.get_property_metadata("children").len());
    Ok(())
}

#[test]
fn testNoDoubleConstraintWhenInstantiatedTwice() -> Result {
    let (metadata, validator) = set_up(ClassMetadata::new(FORM_CLASS))?;

    validator_extension(validator.clone(), None, None, None)?;
    validator_extension(validator, None, None, None)?;

    let constraints = metadata.read().get_constraints();
    assert_eq!(1, constraints.len());
    assert!(constraints[0].downcast_ref::<Form>().is_some());
    Ok(())
}

#[test]
fn testPropertiesInitializedWithEarlyReturn() -> Result {
    let mut metadata = ClassMetadata::new(FORM_CLASS);
    metadata.add_constraint(Arc::new(Form::new(Common::default())))?;
    let (_metadata, validator) = set_up(metadata)?;

    // create with an early return condition
    let extension = validator_extension(validator, None, None, None)?;

    // verify the extension is functional after an early return
    assert_type_guesser(&extension)
}

/// Not in PHP's tests: the validator reads the metadata of the class of an
/// uploaded file, the data of a `FileType` form.
#[test]
fn testAnUploadedFileHasMetadata() -> Result {
    let mut builder = validation::create_validator_builder();
    builder.enable_attribute_mapping()?;
    let validator = builder.get_validator();
    validator_extension(validator.clone(), None, None, None)?;

    let metadata = validator.get_metadata_for(&Value::from(uploaded_file::CLASS))?;
    let constraints = metadata.get_constraints();
    assert_eq!(constraints.len(), 0);
    Ok(())
}
