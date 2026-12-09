//! `RecursiveValidatorTest`: `validateProperty()`, `validatePropertyValue()`,
//! groups, group sequences and group providers.
//!
//! Upstream: symfony/validator Tests/Validator/RecursiveValidatorTest.php

use php_value::{PhpArray, Value};
use symfony_validator::constraints::Common;
use symfony_validator::constraints::group_sequence::{GroupSequence, Step};
use symfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use symfony_validator::constraints::not_null::NotNull;
use symfony_validator::exception::Class;
use symfony_validator::groups::Groups;
use symfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use symfony_validator::validator::{Constraints, ValidatorInterface};

use super::{
    DUMMY_GROUP_PROVIDER, Node, adds, assert_message, asserting, call, callback, callback_in,
    entity_class, group, messages, new_entity, new_reference, noop, property_metadata, set, set_up,
    valid,
};
use crate::class_def::{ClassDef, fixture, group_sequence_provider_entity};
use crate::common::{TestResult, shared};

/// The callbacks of `testValidateProperty()` and `testValidatePropertyValue()`
/// on `firstName` and `lastName`.
fn add_first_and_last_name_callbacks(
    test: &super::Test,
    root: &Value,
    path: &'static str,
) -> TestResult {
    test.metadata().add_property_constraint(
        "firstName",
        callback_in(
            asserting(Node {
                class: Some(entity_class()),
                property: Some("firstName"),
                path,
                group: "Group",
                metadata: Some(property_metadata(&test.metadata, "firstName")),
                root: root.clone(),
                value: Value::string("Bernhard"),
            }),
            &["Group"],
        ),
    )?;
    test.metadata()
        .add_property_constraint("lastName", callback_in(adds("Other violation"), &["Group"]))?;
    Ok(())
}

#[test]
fn testValidateProperty() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "firstName", Value::string("Bernhard"));
    call(&entity, "setLastName", &[Value::string("Schussek")]);
    add_first_and_last_name_callbacks(&test, &entity, "firstName")?;

    let violations = test.validate_property(&entity, "firstName", group("Group"))?;

    assert_message(
        &violations,
        "firstName",
        &entity,
        &Value::string("Bernhard"),
    );
    Ok(())
}

#[test]
fn testValidatePropertyWithoutConstraints() -> TestResult {
    let test = set_up();
    let entity = new_entity();

    let violations = test.validate_property(&entity, "lastName", None)?;

    assert_eq!(
        violations.count(),
        0,
        "->validateProperty() returns no violations if no constraints have been configured for the property being validated"
    );
    Ok(())
}

#[test]
fn testValidatePropertyValue() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    call(&entity, "setLastName", &[Value::string("Schussek")]);
    add_first_and_last_name_callbacks(&test, &entity, "firstName")?;

    let violations = test.validate_property_value(
        &entity,
        "firstName",
        &Value::string("Bernhard"),
        group("Group"),
    )?;

    assert_message(
        &violations,
        "firstName",
        &entity,
        &Value::string("Bernhard"),
    );
    Ok(())
}

#[test]
fn testValidatePropertyValueWithClassName() -> TestResult {
    let test = set_up();
    let bernhard = Value::string("Bernhard");
    add_first_and_last_name_callbacks(&test, &bernhard, "")?;

    let violations = test.validate_property_value(
        &Value::string(entity_class()),
        "firstName",
        &bernhard,
        group("Group"),
    )?;

    assert_message(&violations, "", &bernhard, &bernhard);
    Ok(())
}

#[test]
fn testValidatePropertyValueWithoutConstraints() -> TestResult {
    let test = set_up();
    let entity = new_entity();

    let violations =
        test.validate_property_value(&entity, "lastName", &Value::string("foo"), None)?;

    assert_eq!(
        violations.count(),
        0,
        "->validatePropertyValue() returns no violations if no constraints have been configured for the property being validated"
    );
    Ok(())
}

#[test]
fn testValidateObjectOnlyOncePerGroup() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let reference = new_reference();
    set(&entity, "reference", reference.clone());
    set(&entity, "reference2", reference);

    test.metadata()
        .add_property_constraint("reference", valid())?;
    test.metadata()
        .add_property_constraint("reference2", valid())?;
    test.reference_metadata()
        .add_constraint(callback(adds("Message")))?;

    let violations = test.validate(&entity, None, None)?;

    assert_eq!(violations.count(), 1);
    Ok(())
}

#[test]
fn testValidateDifferentObjectsSeparately() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", new_reference());
    set(&entity, "reference2", new_reference());

    test.metadata()
        .add_property_constraint("reference", valid())?;
    test.metadata()
        .add_property_constraint("reference2", valid())?;
    test.reference_metadata()
        .add_constraint(callback(adds("Message")))?;

    let violations = test.validate(&entity, None, None)?;

    assert_eq!(violations.count(), 2);
    Ok(())
}

/// The two callbacks of `testValidateSingleGroup()` and
/// `testValidateMultipleGroups()`.
fn add_group_1_and_2_callbacks(test: &super::Test) -> TestResult {
    test.metadata()
        .add_constraint(callback_in(adds("Message"), &["Group 1"]))?;
    test.metadata()
        .add_constraint(callback_in(adds("Message"), &["Group 2"]))?;
    Ok(())
}

#[test]
fn testValidateSingleGroup() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    add_group_1_and_2_callbacks(&test)?;

    let violations = test.validate(&entity, None, group("Group 2"))?;

    assert_eq!(violations.count(), 1);
    Ok(())
}

#[test]
fn testValidateMultipleGroups() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    add_group_1_and_2_callbacks(&test)?;

    let violations = test.validate(&entity, None, Some(Groups::from(["Group 1", "Group 2"])))?;

    assert_eq!(violations.count(), 2);
    Ok(())
}

#[test]
fn testValidateInvalidGroup() {
    let cases = [
        (Value::Null, "null"),
        (Value::Int(123), "int"),
        (
            php_value::object::StdClass::object(PhpArray::new()),
            "stdClass",
        ),
    ];
    for (invalid_group, ty) in cases {
        let groups = Value::Array(PhpArray::list([Value::string("Group 1"), invalid_group]));

        let Err(error) = Groups::from_value(&groups) else {
            panic!("expected InvalidArgumentException for {ty}");
        };

        assert!(matches!(error.class, Class::InvalidArgument));
        assert_eq!(
            error.message,
            format!(
                "The validation groups must be an array of strings or \"Symfony\\Component\\Validator\\Constraints\\GroupSequence\" instances, but the array contains \"{ty}\"."
            )
        );
    }
}

#[test]
fn testValidateWithStringableGroup() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    test.metadata()
        .add_constraint(callback_in(adds("Message"), &["Group 1"]))?;
    let stringable_group = Value::new_object(php_value::object::StringableObject::new(
        "class@anonymous",
        "Group 1",
    ));

    let groups = Groups::from_value(&Value::Array(PhpArray::list([stringable_group])))?;
    let violations = test.validate(&entity, None, groups)?;

    assert_eq!(violations.count(), 1);
    Ok(())
}

/// The three callbacks of the default group replacement tests.
fn add_group_1_2_3_callbacks(metadata: &mut ClassMetadata) -> TestResult {
    metadata.add_constraint(callback_in(noop(), &["Group 1"]))?;
    metadata.add_constraint(callback_in(adds("Violation in Group 2"), &["Group 2"]))?;
    metadata.add_constraint(callback_in(adds("Violation in Group 3"), &["Group 3"]))?;
    Ok(())
}

#[test]
fn testReplaceDefaultGroupByGroupSequenceObject() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    add_group_1_2_3_callbacks(&mut test.metadata())?;

    let sequence = GroupSequence::new(["Group 1", "Group 2", "Group 3", "Entity"]);
    test.metadata().set_group_sequence(sequence)?;

    let violations = test.validate(&entity, None, group("Default"))?;

    assert_eq!(messages(&violations), ["Violation in Group 2"]);
    Ok(())
}

#[test]
fn testReplaceDefaultGroupByGroupSequenceArray() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    add_group_1_2_3_callbacks(&mut test.metadata())?;

    let sequence = Value::Array(PhpArray::list(
        ["Group 1", "Group 2", "Group 3", "Entity"].map(Value::string),
    ));
    let Some(sequence) = GroupSequence::from_value(&sequence) else {
        panic!("an array of group names");
    };
    test.metadata().set_group_sequence(sequence)?;

    let violations = test.validate(&entity, None, group("Default"))?;

    assert_eq!(messages(&violations), ["Violation in Group 2"]);
    Ok(())
}

#[test]
fn testPropagateDefaultGroupToReferenceWhenReplacingDefaultGroup() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", new_reference());

    test.metadata()
        .add_property_constraint("reference", valid())?;
    test.reference_metadata().add_constraint(callback_in(
        adds("Violation in Default group"),
        &["Default"],
    ))?;
    test.reference_metadata().add_constraint(callback_in(
        adds("Violation in group sequence"),
        &["Group 1"],
    ))?;

    test.metadata()
        .set_group_sequence(GroupSequence::new(["Group 1", "Entity"]))?;

    let violations = test.validate(&entity, None, group("Default"))?;

    assert_eq!(messages(&violations), ["Violation in Default group"]);
    Ok(())
}

#[test]
fn testValidateCustomGroupWhenDefaultGroupWasReplaced() -> TestResult {
    let test = set_up();
    let entity = new_entity();

    test.metadata().add_constraint(callback_in(
        adds("Violation in other group"),
        &["Other Group"],
    ))?;
    test.metadata().add_constraint(callback_in(
        adds("Violation in group sequence"),
        &["Group 1"],
    ))?;

    test.metadata()
        .set_group_sequence(GroupSequence::new(["Group 1", "Entity"]))?;

    let violations = test.validate(&entity, None, group("Other Group"))?;

    assert_eq!(messages(&violations), ["Violation in other group"]);
    Ok(())
}

/// `['Group 1', ['Group 2', 'Group 3'], 'Entity']` as a PHP array.
fn nested_sequence_array() -> Value {
    Value::Array(PhpArray::list([
        Value::string("Group 1"),
        Value::Array(PhpArray::list(["Group 2", "Group 3"].map(Value::string))),
        Value::string("Entity"),
    ]))
}

#[test]
fn testReplaceDefaultGroup() -> TestResult {
    let cases: [(Value, &[&str]); 4] = [
        (
            Value::new_object(GroupSequence::new([
                "Group 1", "Group 2", "Group 3", "Entity",
            ])),
            &["Violation in Group 2"],
        ),
        (
            Value::Array(PhpArray::list(
                ["Group 1", "Group 2", "Group 3", "Entity"].map(Value::string),
            )),
            &["Violation in Group 2"],
        ),
        (
            Value::new_object(GroupSequence::new([
                Step::from("Group 1"),
                Step::from(["Group 2", "Group 3"]),
                Step::from("Entity"),
            ])),
            &["Violation in Group 2", "Violation in Group 3"],
        ),
        (
            nested_sequence_array(),
            &["Violation in Group 2", "Violation in Group 3"],
        ),
    ];
    for (sequence, assert_violations) in cases {
        replace_default_group(sequence, assert_violations)?;
    }
    Ok(())
}

fn replace_default_group(sequence: Value, assert_violations: &[&str]) -> TestResult {
    let test = set_up();
    let entity = group_sequence_provider_entity().value(&[sequence])?;

    let mut metadata = ClassMetadata::new(&fixture("NestedAttribute\\GroupSequenceProviderEntity"));
    add_group_1_2_3_callbacks(&mut metadata)?;
    metadata.set_group_sequence_provider(true)?;
    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(metadata));

    let violations = test.validate(&entity, None, group("Default"))?;

    assert_eq!(messages(&violations), assert_violations);
    Ok(())
}

/// `new NotBlank(groups: ['foo'])`.
fn not_blank_in_foo() -> symfony_validator::ConstraintRef {
    shared(NotBlank::new(NotBlankOptions {
        common: Common {
            groups: Some(vec!["foo".to_owned()]),
            ..Common::default()
        },
        ..NotBlankOptions::default()
    }))
}

#[test]
fn testGroupProvider() -> TestResult {
    let test = set_up();
    let class = fixture("Attribute\\GroupProviderDto");
    let dto = ClassDef::of(&class).value(&[])?;

    let mut metadata = ClassMetadata::new(&class);
    metadata.add_property_constraint("firstName", not_blank_in_foo())?;
    metadata.add_property_constraint("lastName", not_blank_in_foo())?;
    metadata.set_group_provider(Some(DUMMY_GROUP_PROVIDER.to_owned()));
    metadata.set_group_sequence_provider(true)?;
    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(metadata));

    let violations = test.validate(&dto, None, group("Default"))?;

    assert_eq!(violations.count(), 2);
    Ok(())
}

#[test]
fn testValidateConstraintWithoutGroup() -> TestResult {
    let test = set_up();

    let violations = test.validator.validate(
        &Value::Null,
        Some(Constraints::One(shared(NotNull::default_constraint()))),
        None,
    )?;

    assert_eq!(violations.count(), 1);
    Ok(())
}

#[test]
fn testValidateWithEmptyArrayAsConstraint() -> TestResult {
    let test = set_up();

    let violations = test.validator.validate(
        &Value::string("value"),
        Some(Constraints::List(Vec::new())),
        None,
    )?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testGroupSequenceAbortsAfterFailedGroup() -> TestResult {
    let test = set_up();
    let entity = new_entity();

    test.metadata()
        .add_constraint(callback_in(noop(), &["Group 1"]))?;
    test.metadata()
        .add_constraint(callback_in(adds("Message 1"), &["Group 2"]))?;
    test.metadata()
        .add_constraint(callback_in(adds("Message 2"), &["Group 3"]))?;

    let sequence = GroupSequence::new(["Group 1", "Group 2", "Group 3"]);
    let violations = test.validator.validate(
        &entity,
        Some(Constraints::One(valid())),
        Some(Groups::from(sequence)),
    )?;

    assert_eq!(messages(&violations), ["Message 1"]);
    Ok(())
}

#[test]
fn testGroupSequenceIncludesReferences() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", new_reference());

    test.metadata()
        .add_property_constraint("reference", valid())?;
    test.reference_metadata()
        .add_constraint(callback_in(adds("Reference violation 1"), &["Group 1"]))?;
    test.reference_metadata()
        .add_constraint(callback_in(adds("Reference violation 2"), &["Group 2"]))?;

    let sequence = GroupSequence::new(["Group 1", "Entity"]);
    let violations = test.validator.validate(
        &entity,
        Some(Constraints::One(valid())),
        Some(Groups::from(sequence)),
    )?;

    assert_eq!(messages(&violations), ["Reference violation 1"]);
    Ok(())
}
