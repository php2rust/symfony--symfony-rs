//! `RecursiveValidatorTest`: `validateProperty()`, `validatePropertyValue()`,
//! groups, group sequences and group providers.
//!
//! Upstream: symfony/validator Tests/Validator/RecursiveValidatorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::callback::CallbackTarget;
use php2rs_rustfony_validator::constraints::group_sequence::{GroupSequence, Step};
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::groups::{Group, Groups};
use php2rs_rustfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use php2rs_rustfony_validator::validation::create_validator_builder;
use php2rs_rustfony_validator::validator::recursive_contextual_validator::{
    GroupProviderLocator, ProvidedGroups,
};
use php2rs_rustfony_validator::validator::{Constraints, ValidatorInterface};
use php2rs_rustfony_validator::{ConstraintRef, Error};

use super::{
    DUMMY_GROUP_PROVIDER, Node, adds, as_metadata, assert_message, asserting, call, callback,
    callback_in, entity_class, group, messages, new_entity, new_reference, noop, property_metadata,
    same_metadata, set, set_up, valid,
};
use crate::class_def::{
    ClassDef, cascaded_child, declare_fixtures, fixture, group_sequence_provider_entity,
};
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
            php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new()),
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
    let stringable_group = Value::new_object(
        php2rs_compatibility_tools::value::object::StringableObject::new(
            "class@anonymous",
            "Group 1",
        ),
    );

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
fn not_blank_in_foo() -> php2rs_rustfony_validator::ConstraintRef {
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

/// `new NotBlank(groups: $groups)`, or `new NotBlank()`.
fn not_blank(groups: Option<&[&str]>) -> ConstraintRef {
    shared(NotBlank::new(NotBlankOptions {
        common: Common {
            groups: groups.map(super::groups),
            ..Common::default()
        },
        ..NotBlankOptions::default()
    }))
}

#[test]
fn testValidatePropertyValueValidatesEachValueInTheSameContext() -> TestResult {
    let test = set_up();
    test.metadata()
        .add_property_constraint("firstName", not_blank(None))?;
    let (bernhard, empty) = (Value::string("Bernhard"), Value::string(""));

    let class = Value::string(entity_class());
    let mut validator = test.validator.start_context(Value::Null);
    validator.validate_property_value(&class, "firstName", &bernhard, None)?;
    validator.validate_property_value(&class, "firstName", &empty, None)?;

    assert_eq!(validator.get_violations().count(), 1);

    let entity = new_entity();
    let mut validator = test.validator.start_context(Value::Null);
    validator.validate_property_value(&entity, "firstName", &bernhard, None)?;
    validator.validate_property_value(&entity, "firstName", &empty, None)?;
    validator.validate_property_value(&entity, "firstName", &Value::Null, None)?;

    assert_eq!(validator.get_violations().count(), 2);
    Ok(())
}

#[test]
fn testValidatePropertyValueDoesNotSkipTheValidationOfTheProperty() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "firstName", Value::string(""));

    test.metadata()
        .add_property_constraint("firstName", not_blank(None))?;
    test.metadata()
        .add_constraint(callback(CallbackTarget::closure(|object, context, _| {
            let validator = context.get_validator();
            validator.in_context(context).validate_property_value(
                object,
                "firstName",
                &Value::string("Bernhard"),
                None,
            )
        })))?;

    let violations = test.validate(&entity, None, None)?;

    assert_eq!(violations.count(), 1);
    assert_eq!(violations.get(0)?.get_property_path(), "firstName");
    assert!(
        violations
            .get(0)?
            .get_invalid_value()
            .identical(&Value::string(""))
    );
    Ok(())
}

#[test]
fn testValidatePropertyValueValidatesConstraintInMultipleGroupsOnce() -> TestResult {
    let test = set_up();
    test.metadata()
        .add_property_constraint("firstName", not_blank(Some(&["Group 1", "Group 2"])))?;
    let both = || Groups::List(vec![Group::from("Group 1"), Group::from("Group 2")]);
    let sequence = GroupSequence::new([Step::Groups(super::groups(&["Group 1", "Group 2"]))]);

    for (object, groups) in [
        (Value::string(entity_class()), both()),
        (new_entity(), both()),
        (new_entity(), Groups::One(Group::from(sequence))),
    ] {
        let violations =
            test.validate_property_value(&object, "firstName", &Value::string(""), Some(groups))?;
        assert_eq!(violations.count(), 1);
    }
    Ok(())
}

/// `provideGroupsWithStepOfReplacedDefaultGroup()`.
const GROUPS_WITH_STEP_OF_REPLACED_DEFAULT_GROUP: [&[&str]; 3] = [
    &["Group 1"],
    &["Group 1", "Default"],
    &["Default", "Group 1"],
];

fn group_list(groups: &[&str]) -> Groups {
    Groups::List(groups.iter().map(|group| Group::from(*group)).collect())
}

#[test]
fn testPropagateGroupToReferenceWhenGroupIsAlsoStepOfReplacedDefaultGroup() -> TestResult {
    for groups in GROUPS_WITH_STEP_OF_REPLACED_DEFAULT_GROUP {
        let test = set_up();
        let entity = new_entity();
        set(&entity, "reference", new_reference());

        let entity_callback_calls = Arc::new(AtomicUsize::new(0));
        let calls = entity_callback_calls.clone();
        let entity_callback = CallbackTarget::closure(move |_, _, _| {
            calls.fetch_add(1, Ordering::Relaxed);
            Ok(())
        });

        test.metadata()
            .add_property_constraint("reference", valid())?;
        test.metadata()
            .add_constraint(callback_in(entity_callback, &["Group 1"]))?;
        test.reference_metadata()
            .add_constraint(callback_in(adds("Violation in Group 1"), &["Group 1"]))?;
        test.metadata()
            .set_group_sequence(GroupSequence::new(["Entity", "Group 1"]))?;

        let violations = test.validate(&entity, None, Some(group_list(groups)))?;

        assert_eq!(
            messages(&violations),
            ["Violation in Group 1"],
            "{groups:?}"
        );
        assert_eq!(violations.get(0)?.get_property_path(), "reference");
        assert_eq!(entity_callback_calls.load(Ordering::Relaxed), 1);
    }
    Ok(())
}

#[test]
fn testPropagateGroupToNestedReferenceWhenGroupIsAlsoStepOfReplacedDefaultGroup() -> TestResult {
    for groups in GROUPS_WITH_STEP_OF_REPLACED_DEFAULT_GROUP {
        let test = set_up();
        let entity = new_entity();
        let reference = new_reference();
        set(&reference, "value", cascaded_child().value(&[])?);
        set(&entity, "reference", reference);

        let mut child_metadata = ClassMetadata::new(&fixture("CascadedChild"));
        child_metadata.add_constraint(callback_in(adds("Violation in Group 1"), &["Group 1"]))?;
        test.metadata_factory
            .add_metadata(&SharedClassMetadata::new(child_metadata));

        test.metadata()
            .add_property_constraint("reference", valid())?;
        test.metadata()
            .set_group_sequence(GroupSequence::new(["Entity"]))?;
        test.reference_metadata()
            .add_property_constraint("value", valid())?;
        test.reference_metadata()
            .set_group_sequence(GroupSequence::new(["Reference", "Group 1"]))?;

        let violations = test.validate(&entity, None, Some(group_list(groups)))?;

        assert_eq!(
            messages(&violations),
            ["Violation in Group 1"],
            "{groups:?}"
        );
        assert_eq!(violations.get(0)?.get_property_path(), "reference.value");
    }
    Ok(())
}

#[test]
fn testValidateGroupAfterReplacedDefaultGroupInContextOfObject() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", new_reference());

    let expected = entity.clone();
    let metadata = as_metadata(&test.metadata);
    let group_2_callback = CallbackTarget::closure(move |value, context, _| {
        assert!(value.identical(&expected));
        assert!(
            context
                .get_object()
                .is_some_and(|object| Value::Object(object.clone()).identical(&expected))
        );
        assert!(same_metadata(context.get_metadata(), &metadata()));
        assert_eq!(context.get_property_path(""), "");

        context
            .build_violation("Violation in Group 2")?
            .at_path("firstName")
            .add_violation()
    });

    test.metadata()
        .add_property_constraint("reference", valid())?;
    test.metadata()
        .add_constraint(callback_in(group_2_callback, &["Group 2"]))?;
    test.metadata()
        .set_group_sequence(GroupSequence::new(["Group 1", "Entity"]))?;

    let violations = test.validate(&entity, None, Some(group_list(&["Default", "Group 2"])))?;

    assert_eq!(messages(&violations), ["Violation in Group 2"]);
    assert_eq!(violations.get(0)?.get_property_path(), "firstName");
    Ok(())
}

#[test]
fn testValidateGroupAfterGroupSequenceInContextOfValue() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", new_reference());

    let expected = entity.clone();
    let group_2_callback = CallbackTarget::closure(move |value, context, _| {
        assert!(value.identical(&expected));
        assert!(context.get_value()?.identical(&expected));
        assert!(context.get_object().is_none());
        assert_eq!(context.get_property_path(""), "");

        context.add_violation("Violation in Group 2", PhpArray::new())
    });

    test.metadata()
        .add_property_constraint("reference", valid())?;

    let constraints = vec![valid(), callback_in(group_2_callback, &["Group 2"])];
    let violations = test.validate(
        &entity,
        Some(Constraints::List(constraints)),
        Some(Groups::List(vec![
            Group::from(GroupSequence::new(["Default"])),
            Group::from("Group 2"),
        ])),
    )?;

    assert_eq!(messages(&violations), ["Violation in Group 2"]);
    assert_eq!(violations.get(0)?.get_property_path(), "");
    Ok(())
}

/// `DummyGroupProvider` and `DummyChildGroupProvider`.
struct ClassAndParentGroupProviders;

impl GroupProviderLocator for ClassAndParentGroupProviders {
    fn get_groups(&self, provider: &str, _object: &Object) -> Result<ProvidedGroups, Error> {
        if provider == DUMMY_GROUP_PROVIDER {
            return Ok(GroupSequence::new(["foo", "bar"]).into());
        }
        assert_eq!(
            provider,
            "Symfony\\Component\\Validator\\Tests\\Dummy\\DummyChildGroupProvider"
        );
        Ok(GroupSequence::new(["baz"]).into())
    }
}

#[test]
fn testGroupProviderOfTheClassTakesPrecedenceOverTheOneOfItsParent() -> TestResult {
    declare_fixtures();
    let mut builder = create_validator_builder();
    let validator = builder
        .enable_attribute_mapping()?
        .set_group_provider_locator(Arc::new(ClassAndParentGroupProviders))
        .get_validator();
    let dto = ClassDef::of(&fixture("Attribute\\GroupProviderChildDto")).value(&[])?;

    let violations = validator.validate(&dto, None, None)?;

    assert_eq!(violations.count(), 1);
    assert_eq!(violations.get(0)?.get_property_path(), "nickname");
    Ok(())
}

/// `new Valid(groups: ['trigger'], restrictGroups: false, traverse: $traverse)`.
fn unrestricted_valid(traverse: bool) -> ConstraintRef {
    shared(trigger_valid(Some(traverse)).with_restrict_groups(false))
}

/// `new Valid(groups: ['trigger'], traverse: $traverse)`.
fn trigger_valid(traverse: Option<bool>) -> Valid {
    Valid::new(
        Common {
            groups: Some(super::groups(&["trigger"])),
            ..Common::default()
        },
        traverse,
    )
}

/// Validates an entity with `reference` in `groups`, its property with the
/// constraint `valid`; the reference adds a violation in the groups
/// `Default` and `other`.
fn trigger_messages(
    reference: Value,
    valid: ConstraintRef,
    groups: &[&str],
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", reference);

    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(ClassMetadata::new(
            "ArrayIterator",
        )));
    test.metadata()
        .add_property_constraint("reference", valid)?;
    test.reference_metadata().add_constraint(callback_in(
        adds("Violation in Default group"),
        &["Default"],
    ))?;
    test.reference_metadata()
        .add_constraint(callback_in(adds("Violation in other group"), &["other"]))?;

    let violations = test.validate(&entity, None, Some(group_list(groups)))?;
    Ok(messages(&violations))
}

#[test]
fn testValidGroupsOnlyTriggerTheCascadeWhenNotRestricting() -> TestResult {
    assert_eq!(
        trigger_messages(
            new_reference(),
            unrestricted_valid(true),
            &["Default", "trigger", "other"]
        )?,
        ["Violation in Default group", "Violation in other group"]
    );
    Ok(())
}

#[test]
fn testValidGroupsNotRestrictingStillHonorTraverse() -> TestResult {
    let mut references = PhpArray::new();
    references.insert("key", new_reference());
    assert_eq!(
        trigger_messages(
            super::array_iterator(references),
            unrestricted_valid(false),
            &["Default", "trigger"]
        )?,
        <[&str; 0]>::default()
    );
    Ok(())
}

#[test]
fn testValidGroupsStillRestrictTheReferenceByDefault() -> TestResult {
    assert_eq!(
        trigger_messages(
            new_reference(),
            shared(trigger_valid(None)),
            &["Default", "trigger"]
        )?,
        <[&str; 0]>::default()
    );
    Ok(())
}

#[test]
fn testValidGroupsNotBeingValidatedDoNotTriggerTheCascade() -> TestResult {
    assert_eq!(
        trigger_messages(new_reference(), unrestricted_valid(true), &["Default"])?,
        <[&str; 0]>::default()
    );
    Ok(())
}

/// Validates an object of `class`, whose child has a value that is too long
/// in the group `my_group`.
fn assert_provider_cascades(class: &str) -> TestResult {
    let mut builder = create_validator_builder();
    let validator = builder.enable_attribute_mapping()?.get_validator();

    let entity = ClassDef::of(&fixture(class))
        .body("getGroupSequence", |_, _| {
            // a plain array, as in the reported case
            Ok(Value::Array(PhpArray::list([
                Value::from("GroupSequenceProviderCascadeEntity"),
                Value::from("my_group"),
            ])))
        })
        .value(&[])?;
    let child = ClassDef::of(&fixture("Attribute\\GroupSequenceProviderCascadeChild")).value(&[])?;
    set(&child, "a", Value::from("too long"));
    set(&entity, "child", child);

    let violations = validator.validate(&entity, None, None)?;

    assert_eq!(violations.count(), 1);
    assert_eq!(violations.get(0)?.get_property_path(), "child.a");
    Ok(())
}

#[test]
fn testGroupSequenceProviderReturningAnArrayCanCascadeTheCurrentGroup() -> TestResult {
    assert_provider_cascades("Attribute\\GroupSequenceProviderCascadeEntity")
}

#[test]
fn testGroupSequenceProviderInheritedFromParentClassCanCascadeTheCurrentGroup() -> TestResult {
    assert_provider_cascades("Attribute\\GroupSequenceProviderCascadeChildEntity")
}

/// Validates an entity whose `Default` group is `sequence`; its reference
/// adds a violation in the groups `Default` and `Group 1`.
fn sequence_messages(sequence: GroupSequence) -> Result<Vec<String>, Box<dyn std::error::Error>> {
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
    test.metadata().set_group_sequence(sequence)?;

    let violations = test.validate(&entity, None, group("Default"))?;
    Ok(messages(&violations))
}

#[test]
fn testPropagateCurrentGroupToReferenceWhenReplacingDefaultGroupAndCascadingCurrentGroup()
-> TestResult {
    // With "cascadeCurrentGroup" enabled, the "Group 1" constraint of the
    // referenced object is validated alongside its "Default" constraints.
    assert_eq!(
        sequence_messages(
            GroupSequence::new(["Group 1", "Entity"]).with_cascade_current_group(true)
        )?,
        ["Violation in Default group", "Violation in group sequence"]
    );
    Ok(())
}

#[test]
fn testDoNotPropagateCurrentGroupToReferenceWhenNotCascadingCurrentGroup() -> TestResult {
    // Without "cascadeCurrentGroup", the referenced object is only validated
    // in the "Default" group, as before
    assert_eq!(
        sequence_messages(GroupSequence::new(["Group 1", "Entity"]))?,
        ["Violation in Default group"]
    );
    Ok(())
}
