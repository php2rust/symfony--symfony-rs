//! Port of ClassMetadataTest.php.
//!
//! Upstream: symfony/validator Tests/Mapping/ClassMetadataTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraint::constraints_eq;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::cascade::Cascade;
use php2rs_rustfony_validator::constraints::group_sequence::GroupSequence;
use php2rs_rustfony_validator::constraints::traverse::Traverse;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::serialization::{
    serialize_class_metadata, unserialize_class_metadata,
};
use php2rs_rustfony_validator::mapping::{CascadingStrategy, MetadataInterface, TraversalStrategy};
use symfony_type_info::class_table;

use crate::class_def::{declare_fixtures, fixture};
use crate::common::{TestResult, shared};
use crate::fixtures::{
    ClassConstraint, ConstraintA, ConstraintB, NestedComposite, PropertyConstraint,
};
use crate::mapping::serialization_test::recorded;

fn class_name() -> String {
    fixture("NestedAttribute\\Entity")
}

fn parent_class() -> String {
    fixture("NestedAttribute\\EntityParent")
}

fn provider_class() -> String {
    fixture("NestedAttribute\\GroupSequenceProviderEntity")
}

fn provider_child_class() -> String {
    fixture("GroupSequenceProviderChildEntity")
}

/// `setUp()`.
fn metadata() -> ClassMetadata {
    declare_fixtures();
    ClassMetadata::new(&class_name())
}

fn groups(groups: &[&str]) -> Vec<String> {
    groups.iter().map(|g| (*g).to_owned()).collect()
}

/// `new ConstraintA()`.
fn a() -> ConstraintRef {
    shared(ConstraintA::new(Value::Null, Value::Null, None))
}

/// `new ConstraintA(null, null, $groups)`.
fn a_in(list: &[&str]) -> ConstraintRef {
    shared(ConstraintA::new(
        Value::Null,
        Value::Null,
        Some(groups(list)),
    ))
}

/// `new ConstraintB(null, $groups)`.
fn b_in(list: &[&str]) -> ConstraintRef {
    shared(ConstraintB::new(Some(groups(list))))
}

fn same(a: &[ConstraintRef], b: &[ConstraintRef]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| std::sync::Arc::ptr_eq(a, b))
}

#[test]
fn testAddConstraintDoesNotAcceptValid() {
    let mut metadata = metadata();
    let result = metadata.add_constraint(shared(Valid::new(Common::default(), None)));
    assert!(matches!(result, Err(e) if e.class == Class::ConstraintDefinition));
}

#[test]
fn testAddConstraintRequiresClassConstraints() {
    let mut metadata = metadata();
    let result = metadata.add_constraint(shared(PropertyConstraint::default()));
    assert!(matches!(result, Err(e) if e.class == Class::ConstraintDefinition));
}

#[test]
fn testAddCompositeConstraintRejectsNestedPropertyConstraints() {
    let mut metadata = metadata();
    let result = metadata.add_constraint(shared(NestedComposite::class_composite(vec![shared(
        PropertyConstraint::default(),
    )])));
    assert!(matches!(
        result,
        Err(e) if e.class == Class::ConstraintDefinition
            && e.message == "The constraint \"Symfony\\Component\\Validator\\Tests\\Fixtures\\PropertyConstraint\" cannot be put on classes."
    ));
}

#[test]
fn testAddCompositeConstraintAcceptsNestedClassConstraints() -> TestResult {
    let mut metadata = metadata();
    let constraint = shared(NestedComposite::class_composite(vec![shared(
        ClassConstraint::default(),
    )]));
    metadata.add_constraint(constraint.clone())?;
    assert!(same(&metadata.get_constraints(), &[constraint]));
    Ok(())
}

#[test]
fn testAddPropertyConstraints() -> TestResult {
    let mut metadata = metadata();
    metadata.add_property_constraint("firstName", a())?;
    metadata.add_property_constraint("lastName", shared(ConstraintB::default()))?;

    assert_eq!(
        metadata.get_constrained_properties(),
        ["firstName", "lastName"]
    );
    Ok(())
}

#[test]
fn testAddMultiplePropertyConstraints() -> TestResult {
    let mut metadata = metadata();
    metadata.add_property_constraints("lastName", vec![a(), shared(ConstraintB::default())])?;

    let constraints = [a_in(&["Default", "Entity"]), b_in(&["Default", "Entity"])];

    let properties = metadata.get_property_metadata("lastName");

    assert_eq!(properties.len(), 1);
    assert_eq!(properties[0].get_name(), "lastName");
    assert!(constraints_eq(
        &constraints,
        &properties[0].get_constraints()
    ));
    Ok(())
}

#[test]
fn testAddGetterConstraints() -> TestResult {
    let mut metadata = metadata();
    metadata.add_getter_constraint("lastName", a())?;
    metadata.add_getter_constraint("lastName", shared(ConstraintB::default()))?;

    let constraints = [a_in(&["Default", "Entity"]), b_in(&["Default", "Entity"])];

    let properties = metadata.get_property_metadata("lastName");

    assert_eq!(properties.len(), 1);
    assert_eq!(properties[0].get_name(), "getLastName");
    assert!(constraints_eq(
        &constraints,
        &properties[0].get_constraints()
    ));
    Ok(())
}

#[test]
fn testAddMultipleGetterConstraints() -> TestResult {
    let mut metadata = metadata();
    metadata.add_getter_constraints("lastName", vec![a(), shared(ConstraintB::default())])?;

    let constraints = [a_in(&["Default", "Entity"]), b_in(&["Default", "Entity"])];

    let properties = metadata.get_property_metadata("lastName");

    assert_eq!(properties.len(), 1);
    assert_eq!(properties[0].get_name(), "getLastName");
    assert!(constraints_eq(
        &constraints,
        &properties[0].get_constraints()
    ));
    Ok(())
}

#[test]
fn testMergeConstraintsMergesClassConstraints() -> TestResult {
    let mut metadata = metadata();
    let mut parent = ClassMetadata::new(&parent_class());
    parent.add_constraint(a())?;

    metadata.merge_constraints(&parent)?;
    metadata.add_constraint(a())?;

    let constraints = [
        a_in(&["Default", "EntityParent", "Entity"]),
        a_in(&["Default", "Entity"]),
    ];

    assert!(constraints_eq(&constraints, &metadata.get_constraints()));
    Ok(())
}

#[test]
fn testMergeConstraintsMergesMemberConstraints() -> TestResult {
    let mut metadata = metadata();
    let mut parent = ClassMetadata::new(&parent_class());
    parent.add_property_constraint("firstName", a())?;
    parent.add_property_constraint("firstName", b_in(&["foo"]))?;

    metadata.add_property_constraint("firstName", a())?;
    metadata.merge_constraints(&parent)?;

    let constraint_a1 = a_in(&["Default", "EntityParent", "Entity"]);
    let constraint_a2 = a_in(&["Default", "Entity"]);
    let constraint_b = b_in(&["foo"]);

    let members = metadata.get_property_metadata("firstName");

    assert_eq!(members.len(), 2);
    assert_eq!(members[0].get_class_name(), class_name());
    assert!(constraints_eq(
        std::slice::from_ref(&constraint_a2),
        &members[0].get_constraints()
    ));
    assert!(constraints_eq(
        std::slice::from_ref(&constraint_a2),
        &members[0].find_constraints("Default")
    ));
    assert!(constraints_eq(
        &[constraint_a2],
        &members[0].find_constraints("Entity")
    ));

    assert_eq!(members[1].get_class_name(), parent_class());
    assert!(constraints_eq(
        &[constraint_a1.clone(), constraint_b.clone()],
        &members[1].get_constraints()
    ));
    assert!(constraints_eq(
        std::slice::from_ref(&constraint_a1),
        &members[1].find_constraints("Default")
    ));
    assert!(constraints_eq(
        std::slice::from_ref(&constraint_a1),
        &members[1].find_constraints("Entity")
    ));
    assert!(constraints_eq(
        &[constraint_a1],
        &members[1].find_constraints("EntityParent")
    ));
    assert!(constraints_eq(
        &[constraint_b],
        &members[1].find_constraints("foo")
    ));
    Ok(())
}

#[test]
fn testMemberMetadatas() -> TestResult {
    let mut metadata = metadata();
    metadata.add_property_constraint("firstName", a())?;

    assert!(metadata.has_property_metadata("firstName"));
    assert!(!metadata.has_property_metadata("non_existent_field"));
    Ok(())
}

#[test]
fn testMergeConstraintsKeepsPrivateMembersSeparate() -> TestResult {
    let mut metadata = metadata();
    let mut parent = ClassMetadata::new(&parent_class());
    parent.add_property_constraint("internal", a())?;

    metadata.merge_constraints(&parent)?;
    metadata.add_property_constraint("internal", a())?;

    let parent_constraints = [a_in(&["Default", "EntityParent", "Entity"])];
    let constraints = [a_in(&["Default", "Entity"])];

    let members = metadata.get_property_metadata("internal");

    assert_eq!(members.len(), 2);
    assert_eq!(members[0].get_class_name(), parent_class());
    assert!(constraints_eq(
        &parent_constraints,
        &members[0].get_constraints()
    ));
    assert_eq!(members[1].get_class_name(), class_name());
    assert!(constraints_eq(&constraints, &members[1].get_constraints()));
    Ok(())
}

#[test]
fn testGetReflectionClass() {
    let metadata = metadata();
    let refl_class = class_table::get(&class_name()).map(|entry| entry.info.clone());

    assert_eq!(metadata.get_reflection_class(), refl_class);
}

#[test]
fn testGroupSequencesWorkIfContainingDefaultGroup() -> TestResult {
    let mut metadata = metadata();
    let default_group = metadata.get_default_group().to_owned();
    metadata.set_group_sequence(GroupSequence::new(["Foo", default_group.as_str()]))?;

    assert!(metadata.get_group_sequence().is_some());
    Ok(())
}

#[test]
fn testGroupSequencesFailIfNotContainingDefaultGroup() {
    let mut metadata = metadata();
    let result = metadata.set_group_sequence(GroupSequence::new(["Foo", "Bar"]));
    assert!(matches!(result, Err(e) if e.class == Class::GroupDefinition));
}

#[test]
fn testGroupSequencesFailIfContainingDefault() {
    let mut metadata = metadata();
    let default_group = metadata.get_default_group().to_owned();
    let result = metadata.set_group_sequence(GroupSequence::new([
        "Foo",
        default_group.as_str(),
        php2rs_rustfony_validator::DEFAULT_GROUP,
    ]));
    assert!(matches!(result, Err(e) if e.class == Class::GroupDefinition));
}

#[test]
fn testGroupSequenceFailsIfGroupSequenceProviderIsSet() -> TestResult {
    declare_fixtures();
    let mut metadata = ClassMetadata::new(&provider_class());
    metadata.set_group_sequence_provider(true)?;

    let result =
        metadata.set_group_sequence(GroupSequence::new(["GroupSequenceProviderEntity", "Foo"]));
    assert!(matches!(result, Err(e) if e.class == Class::GroupDefinition));
    Ok(())
}

#[test]
fn testGroupSequenceProviderFailsIfGroupSequenceIsSet() -> TestResult {
    declare_fixtures();
    let mut metadata = ClassMetadata::new(&provider_class());
    metadata.set_group_sequence(GroupSequence::new(["GroupSequenceProviderEntity", "Foo"]))?;

    let result = metadata.set_group_sequence_provider(true);
    assert!(matches!(result, Err(e) if e.class == Class::GroupDefinition));
    Ok(())
}

#[test]
fn testGroupSequenceProviderFailsIfDomainClassIsInvalid() {
    declare_fixtures();
    let mut metadata = ClassMetadata::new("stdClass");
    let result = metadata.set_group_sequence_provider(true);
    assert!(matches!(result, Err(e) if e.class == Class::GroupDefinition));
}

#[test]
fn testGroupSequenceProvider() -> TestResult {
    declare_fixtures();
    let mut metadata = ClassMetadata::new(&provider_class());
    metadata.set_group_sequence_provider(true)?;
    assert!(metadata.is_group_sequence_provider());
    Ok(())
}

#[test]
fn testMergeConstraintsMergesGroupSequenceProvider() -> TestResult {
    declare_fixtures();
    let mut parent = ClassMetadata::new(&provider_class());
    parent.set_group_sequence_provider(true)?;

    let mut metadata = ClassMetadata::new(&provider_child_class());
    metadata.merge_constraints(&parent)?;

    assert!(metadata.is_group_sequence_provider());
    Ok(())
}

/// `new ClassMetadata(self::PROVIDERCLASS)` with the group provider
/// `parent_provider`.
fn parent_with_group_provider() -> Result<ClassMetadata, php2rs_rustfony_validator::Error> {
    declare_fixtures();
    let mut parent = ClassMetadata::new(&provider_class());
    parent.set_group_provider(Some("parent_provider".to_owned()));
    parent.set_group_sequence_provider(true)?;
    Ok(parent)
}

#[test]
fn testMergeConstraintsKeepsGroupProviderOfTheClass() -> TestResult {
    let parent = parent_with_group_provider()?;

    let mut metadata = ClassMetadata::new(&provider_child_class());
    metadata.set_group_provider(Some("child_provider".to_owned()));
    metadata.set_group_sequence_provider(true)?;
    metadata.merge_constraints(&parent)?;

    assert!(metadata.is_group_sequence_provider());
    assert_eq!(metadata.get_group_provider(), Some("child_provider"));
    Ok(())
}

#[test]
fn testMergeConstraintsKeepsGroupSequenceProviderOfTheClass() -> TestResult {
    let parent = parent_with_group_provider()?;

    let mut metadata = ClassMetadata::new(&provider_child_class());
    metadata.set_group_sequence_provider(true)?;
    metadata.merge_constraints(&parent)?;

    assert!(metadata.is_group_sequence_provider());
    assert_eq!(metadata.get_group_provider(), None);
    Ok(())
}

#[test]
fn testMergeConstraintsMergesTraversalStrategy() -> TestResult {
    let mut metadata = metadata();
    let mut traversable = ClassMetadata::new(&fixture("CustomArrayObject"));
    traversable.add_constraint(shared(Traverse::new(Some(false))))?;

    metadata.merge_constraints(&traversable)?;

    assert_eq!(metadata.get_traversal_strategy(), TraversalStrategy::NONE);
    Ok(())
}

#[test]
fn testMergeConstraintsDoesNotOverrideExplicitTraversalStrategy() -> TestResult {
    let mut metadata = metadata();
    let mut traversable = ClassMetadata::new(&fixture("CustomArrayObject"));
    traversable.add_constraint(shared(Traverse::new(Some(false))))?;

    metadata.add_constraint(shared(Traverse::new(None)))?;
    metadata.merge_constraints(&traversable)?;

    assert_eq!(
        metadata.get_traversal_strategy(),
        TraversalStrategy::TRAVERSE
    );
    Ok(())
}

/// <https://github.com/symfony/symfony/issues/11604>.
#[test]
fn testGetPropertyMetadataReturnsEmptyArrayWithoutConfiguredMetadata() {
    let metadata = metadata();
    assert_eq!(
        metadata.get_property_metadata("foo").len(),
        0,
        "->getPropertyMetadata() returns an empty collection if no metadata is configured for the given property"
    );
}

#[test]
fn testCascadeConstraint() -> TestResult {
    declare_fixtures();
    let mut metadata = ClassMetadata::new(&fixture("CascadingEntity"));

    metadata.add_constraint(shared(Cascade::new(Vec::new())))?;

    assert_eq!(
        metadata.get_cascading_strategy(),
        CascadingStrategy::Cascade
    );
    assert_eq!(
        metadata.get_constrained_properties(),
        ["requiredChild", "optionalChild", "staticChild", "children"]
    );
    Ok(())
}

#[test]
fn testCascadeConstraintWithUnionTypeProperties() -> TestResult {
    declare_fixtures();
    let mut metadata = ClassMetadata::new(&fixture("CascadingEntityUnion"));
    metadata.add_constraint(shared(Cascade::new(Vec::new())))?;

    assert_eq!(
        metadata.get_cascading_strategy(),
        CascadingStrategy::Cascade
    );
    assert_eq!(
        metadata.get_constrained_properties(),
        [
            "classes",
            "classAndArray",
            "classAndNull",
            "arrayAndNull",
            "classAndArrayAndNull"
        ]
    );
    Ok(())
}

#[test]
fn testCascadeConstraintWithIntersectionTypeProperties() -> TestResult {
    declare_fixtures();
    let mut metadata = ClassMetadata::new(&fixture("CascadingEntityIntersection"));
    metadata.add_constraint(shared(Cascade::new(Vec::new())))?;

    assert_eq!(
        metadata.get_cascading_strategy(),
        CascadingStrategy::Cascade
    );
    assert_eq!(metadata.get_constrained_properties(), ["classes"]);
    Ok(())
}

#[test]
fn testCascadeConstraintWithExcludedProperties() -> TestResult {
    declare_fixtures();
    let mut metadata = ClassMetadata::new(&fixture("CascadingEntity"));

    metadata.add_constraint(shared(Cascade::new(vec![
        "requiredChild".to_owned(),
        "optionalChild".to_owned(),
    ])))?;

    assert_eq!(
        metadata.get_cascading_strategy(),
        CascadingStrategy::Cascade
    );
    assert_eq!(
        metadata.get_constrained_properties(),
        ["staticChild", "children"]
    );
    Ok(())
}

#[test]
fn testSerialize() -> TestResult {
    let mut metadata = metadata();
    metadata.add_constraint(shared(ConstraintA::new(
        Value::from("A"),
        Value::Null,
        None,
    )))?;
    metadata.add_constraint(b_in(&["TestGroup"]))?;
    metadata.add_property_constraint("firstName", a())?;
    metadata.add_getter_constraint("lastName", shared(ConstraintB::default()))?;

    let serialized = serialize_class_metadata(&metadata)?;
    // the serialized form is PHP's (`scripts/record.sh validator-serialize`)
    assert_eq!(
        serialized.to_string_lossy(),
        String::from_utf8_lossy(&recorded("class"))
    );
    assert_eq!(metadata, unserialize_class_metadata(serialized.as_bytes())?);
    Ok(())
}

/// `new Valid()`, or `new Valid(groups: $groups, restrictGroups: false)`.
fn valid(trigger: Option<&[&str]>) -> ConstraintRef {
    shared(
        Valid::new(
            Common {
                groups: trigger.map(groups),
                ..Common::default()
            },
            None,
        )
        .with_restrict_groups(trigger.is_none()),
    )
}

#[test]
fn testCascadeGroupsSurviveSerialization() -> TestResult {
    let mut metadata = metadata();
    metadata.add_property_constraint("firstName", valid(Some(&["trigger"])))?;

    let serialized = serialize_class_metadata(&metadata)?;
    let metadata = unserialize_class_metadata(serialized.as_bytes())?;

    assert_eq!(
        metadata.get_property_metadata("firstName")[0].get_cascade_groups(),
        Some(groups(&["trigger"])).as_deref()
    );
    Ok(())
}

#[test]
fn testMetadataSerializedBeforeCascadeGroupsExistedStillCascades() -> TestResult {
    let mut metadata = metadata();
    metadata.add_property_constraint("firstName", valid(None))?;

    // a validator.mapping.cache entry written by a version that did not
    // know the key
    let legacy = serialize_class_metadata(&metadata)?
        .to_string_lossy()
        .replace("cascadeGroups", "zzzzzzzzzzzzz");
    let metadata = unserialize_class_metadata(legacy.as_bytes())?;
    let property_metadata = metadata.get_property_metadata("firstName")[0];

    assert_eq!(property_metadata.get_cascade_groups(), None);
    assert_eq!(
        property_metadata.get_cascading_strategy(),
        CascadingStrategy::Cascade
    );
    Ok(())
}

#[test]
fn testGroupSequenceAcceptsTheClassConstantAsTheDefaultGroup() -> TestResult {
    let mut metadata = metadata();
    metadata.set_group_sequence(GroupSequence::new(["Foo".to_owned(), class_name()]))?;

    assert_eq!(
        metadata.get_group_sequence().map(|s| s.groups.clone()),
        Some(GroupSequence::new(["Foo", "Entity"]).groups)
    );
    Ok(())
}

#[test]
fn testGroupSequenceWithTheClassConstantKeepsCascadingTheCurrentGroup() -> TestResult {
    let mut metadata = metadata();
    let sequence = GroupSequence::new([class_name(), "Foo".to_owned()]);
    metadata.set_group_sequence(sequence.with_cascade_current_group(true))?;

    assert_eq!(
        metadata.get_group_sequence(),
        Some(&GroupSequence::new(["Entity", "Foo"]).with_cascade_current_group(true))
    );
    Ok(())
}

#[test]
fn testGroupSequenceLeavesForeignClassNamesUntouched() {
    let mut metadata = metadata();
    let result = metadata.set_group_sequence(GroupSequence::new(["Foo", ConstraintA::CLASS]));
    assert!(matches!(result, Err(e) if e.class == Class::GroupDefinition));
}

#[test]
fn testMergeConstraintsMergesCascadeCurrentGroupWithGroupProvider() -> TestResult {
    declare_fixtures();
    let mut parent = ClassMetadata::new(&provider_class());
    parent.set_group_provider(Some("parent_provider".to_owned()));
    parent.set_cascade_current_group(true);
    parent.set_group_sequence_provider(true)?;

    let mut metadata = ClassMetadata::new(&provider_child_class());
    metadata.merge_constraints(&parent)?;

    assert!(metadata.is_group_sequence_provider());
    assert_eq!(metadata.get_group_provider(), Some("parent_provider"));
    assert!(metadata.get_cascade_current_group());
    Ok(())
}
