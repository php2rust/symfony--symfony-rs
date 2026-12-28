//! Port of CascadeTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CascadeTest.php

use php2rs_rustfony_validator::constraints::cascade::Cascade;
use php2rs_rustfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use php2rs_rustfony_validator::mapping::factory::MetadataFactoryInterface as _;
use php2rs_rustfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};
use php2rs_rustfony_validator::mapping::{CascadingStrategy, MetadataInterface};
use php2rs_rustfony_validator::validation::create_validator_builder;
use php2rs_rustfony_validator::validator::ValidatorInterface as _;

use crate::class_def::{ClassDef, fixture};
use crate::common::{CONSTRAINTS_TESTS, TestResult};

#[test]
fn testCascadeAttribute() -> TestResult {
    crate::class_def::declare_fixtures();
    let mut metadata = ClassMetadata::new(&format!("{CONSTRAINTS_TESTS}CascadeDummy"));
    let loader = AttributeLoader::default();
    assert_eq!(metadata.get_cascading_strategy(), CascadingStrategy::None);
    assert!(loader.load_class_metadata(&mut metadata)?);
    assert_eq!(
        metadata.get_cascading_strategy(),
        CascadingStrategy::Cascade
    );
    Ok(())
}

/// `['foo' => 0, 'bar' => 1]`: the names, in order.
#[test]
fn testExcludeProperties() {
    let constraint = Cascade::new(vec!["foo".to_owned(), "bar".to_owned()]);
    assert_eq!(constraint.exclude, ["foo", "bar"]);
}

#[test]
fn testCascadeSkipsWriteOnlyVirtualProperties() -> TestResult {
    crate::class_def::declare_fixtures();
    let mut builder = create_validator_builder();
    let validator = builder.enable_attribute_mapping()?.get_validator();

    let entity = ClassDef::of(&fixture("WriteOnlyVirtualPropertyEntity")).value(&[])?;

    assert_eq!(validator.validate(&entity, None, None)?.count(), 0);

    let metadata = validator.get_metadata_for(&entity)?;
    let metadata = metadata
        .downcast_ref::<SharedClassMetadata>()
        .ok_or("a ClassMetadata")?
        .read();
    assert!(metadata.has_property_metadata("child"));
    assert!(!metadata.has_property_metadata("writeOnlyChild"));
    Ok(())
}
