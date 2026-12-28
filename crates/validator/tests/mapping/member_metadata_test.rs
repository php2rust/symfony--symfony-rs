//! Port of MemberMetadataTest.php. `TestMemberMetadata` reads nothing, so a
//! `GetterMetadata` stands in for it: the tests only add constraints.
//!
//! Upstream: symfony/validator Tests/Mapping/MemberMetadataTest.php

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::collection::{Collection, CollectionOptions, Field};
use php2rs_rustfony_validator::constraints::existence::Required;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::mapping::MetadataInterface;
use php2rs_rustfony_validator::mapping::member_metadata::MemberMetadata;
use php2rs_rustfony_validator::mapping::serialization::{
    serialize_member_metadata, unserialize_member_metadata,
};

use crate::class_def::{declare_fixtures, fixture};
use crate::common::{TestResult, shared};
use crate::fixtures::{
    ClassConstraint, ConstraintA, ConstraintB, NestedComposite, PropertyConstraint,
};
use crate::mapping::serialization_test::recorded;

/// `setUp()`: `new TestMemberMetadata(Entity::class, 'getLastName',
/// 'lastName')`.
fn metadata() -> Result<MemberMetadata, php2rs_rustfony_validator::Error> {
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

/// `new Collection(['field1' => new Required([$constraint])])`.
fn collection_of(
    constraint: php2rs_rustfony_validator::ConstraintRef,
) -> Result<php2rs_rustfony_validator::ConstraintRef, php2rs_rustfony_validator::Error> {
    let required = shared(Required::new(vec![constraint.into()], Common::default())?);
    Ok(shared(Collection::new(
        Some(vec![(Key::from("field1"), Field::One(required.into()))]),
        CollectionOptions::default(),
    )?))
}

#[test]
fn testAddCompositeConstraintRejectsDeepNestedClassConstraints() -> TestResult {
    let mut metadata = metadata()?;
    let result = metadata.add_constraint(collection_of(shared(ClassConstraint::default()))?);
    assert!(matches!(
        result,
        Err(e) if e.class == Class::ConstraintDefinition
            && e.message == "The constraint \"Symfony\\Component\\Validator\\Tests\\Fixtures\\ClassConstraint\" cannot be put on properties or getters."
    ));
    Ok(())
}

#[test]
fn testAddCompositeConstraintAcceptsDeepNestedPropertyConstraints() -> TestResult {
    let mut metadata = metadata()?;
    let constraint = collection_of(shared(PropertyConstraint::default()))?;
    metadata.add_constraint(constraint.clone())?;
    let constraints = metadata.get_constraints();
    assert_eq!(constraints.len(), 1);
    assert!(std::sync::Arc::ptr_eq(&constraints[0], &constraint));
    Ok(())
}

/// `unserialize(serialize($this->metadata))` equals the metadata, and the
/// serialized form is PHP's (`scripts/record.sh validator-serialize`).
fn assert_round_trip(metadata: &MemberMetadata, case: &str) -> TestResult {
    let serialized = serialize_member_metadata(metadata)?;
    assert_eq!(
        serialized.to_string_lossy(),
        String::from_utf8_lossy(&recorded(case))
    );
    assert_eq!(
        *metadata,
        unserialize_member_metadata(serialized.as_bytes())?
    );
    Ok(())
}

#[test]
fn testSerialize() -> TestResult {
    let mut metadata = metadata()?;
    metadata.add_constraint(shared(ConstraintA::new(
        Value::from("A"),
        Value::Null,
        None,
    )))?;
    metadata.add_constraint(shared(ConstraintB::new(Some(vec!["TestGroup".to_owned()]))))?;
    assert_round_trip(&metadata, "member")
}

#[test]
fn testSerializeCollectionCascaded() -> TestResult {
    let mut metadata = metadata()?;
    metadata.add_constraint(shared(Valid::new(Common::default(), Some(true))))?;
    assert_round_trip(&metadata, "member Valid(traverse: true)")
}

#[test]
fn testSerializeCollectionNotCascaded() -> TestResult {
    let mut metadata = metadata()?;
    metadata.add_constraint(shared(Valid::new(Common::default(), Some(false))))?;
    assert_round_trip(&metadata, "member Valid(traverse: false)")
}
