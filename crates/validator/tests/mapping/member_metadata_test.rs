//! Port of MemberMetadataTest.php. `TestMemberMetadata` reads nothing, so a
//! `GetterMetadata` stands in for it: the tests only add constraints.
//!
//! Upstream: symfony/validator Tests/Mapping/MemberMetadataTest.php

use symfony_validator::exception::Class;
use symfony_validator::mapping::MetadataInterface;
use symfony_validator::mapping::member_metadata::MemberMetadata;

use crate::class_def::{declare_fixtures, fixture};
use crate::common::{TestResult, shared};
use crate::fixtures::{ClassConstraint, NestedComposite, PropertyConstraint};

/// `setUp()`: `new TestMemberMetadata(Entity::class, 'getLastName',
/// 'lastName')`.
fn metadata() -> Result<MemberMetadata, symfony_validator::Error> {
    declare_fixtures();
    MemberMetadata::getter(
        &fixture("NestedAttribute\\Entity"),
        "lastName",
        Some("getLastName"),
    )
}

#[test]
fn testAddConstraintRequiresClassConstraints() -> TestResult {
    let mut metadata = metadata()?;
    let result = metadata.add_constraint(shared(ClassConstraint::default()));
    assert!(matches!(result, Err(e) if e.class == Class::ConstraintDefinition));
    Ok(())
}

#[test]
fn testAddCompositeConstraintRejectsNestedClassConstraints() -> TestResult {
    let mut metadata = metadata()?;
    let result =
        metadata.add_constraint(shared(NestedComposite::property_composite(vec![shared(
            ClassConstraint::default(),
        )])));
    assert!(matches!(
        result,
        Err(e) if e.class == Class::ConstraintDefinition
            && e.message == "The constraint \"Symfony\\Component\\Validator\\Tests\\Fixtures\\ClassConstraint\" cannot be put on properties or getters."
    ));
    Ok(())
}

#[test]
fn testAddCompositeConstraintAcceptsNestedPropertyConstraints() -> TestResult {
    let mut metadata = metadata()?;
    let constraint = shared(NestedComposite::property_composite(vec![shared(
        PropertyConstraint::default(),
    )]));
    metadata.add_constraint(constraint.clone())?;
    let constraints = metadata.get_constraints();
    assert_eq!(constraints.len(), 1);
    assert!(std::sync::Arc::ptr_eq(&constraints[0], &constraint));
    Ok(())
}
