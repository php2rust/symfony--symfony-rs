//! `RecursiveValidatorTest`: values, class, property and getter nodes,
//! arrays, traversables and references.
//!
//! Upstream: symfony/validator Tests/Validator/RecursiveValidatorTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};

use super::{
    Node, array, array_iterator, as_metadata, assert_message, asserting, call, callback,
    callback_in, constraint_methods, entity_class, group, int_keyed, message_callback, new_entity,
    new_reference, noop, property_metadata, reference_class, set, set_up, valid, valid_traverse,
};
use crate::common::TestResult;

#[test]
fn testValidate() -> TestResult {
    let test = set_up();
    let bernhard = Value::string("Bernhard");
    let constraint = callback_in(
        asserting(Node {
            class: None,
            property: None,
            path: "",
            group: "Group",
            metadata: None,
            root: bernhard.clone(),
            value: bernhard.clone(),
        }),
        &["Group"],
    );

    let violations = test.validate(&bernhard, Some(constraint.into()), group("Group"))?;

    assert_message(&violations, "", &bernhard, &bernhard);
    Ok(())
}

#[test]
fn testClassConstraint() -> TestResult {
    let test = set_up();
    let entity = new_entity();

    test.metadata().add_constraint(callback_in(
        asserting(Node {
            class: Some(entity_class()),
            property: None,
            path: "",
            group: "Group",
            metadata: Some(as_metadata(&test.metadata)),
            root: entity.clone(),
            value: entity.clone(),
        }),
        &["Group"],
    ))?;

    let violations = test.validate(&entity, None, group("Group"))?;

    assert_message(&violations, "", &entity, &entity);
    Ok(())
}

#[test]
fn testPropertyConstraint() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "firstName", Value::string("Bernhard"));

    test.metadata().add_property_constraint(
        "firstName",
        callback_in(
            asserting(Node {
                class: Some(entity_class()),
                property: Some("firstName"),
                path: "firstName",
                group: "Group",
                metadata: Some(property_metadata(&test.metadata, "firstName")),
                root: entity.clone(),
                value: Value::string("Bernhard"),
            }),
            &["Group"],
        ),
    )?;

    let violations = test.validate(&entity, None, group("Group"))?;

    assert_message(
        &violations,
        "firstName",
        &entity,
        &Value::string("Bernhard"),
    );
    Ok(())
}

#[test]
fn testGetterConstraint() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    call(&entity, "setLastName", &[Value::string("Schussek")]);

    test.metadata().add_getter_constraint(
        "lastName",
        callback_in(
            asserting(Node {
                class: Some(entity_class()),
                property: Some("lastName"),
                path: "lastName",
                group: "Group",
                metadata: Some(property_metadata(&test.metadata, "lastName")),
                root: entity.clone(),
                value: Value::string("Schussek"),
            }),
            &["Group"],
        ),
    )?;

    let violations = test.validate(&entity, None, group("Group"))?;

    assert_message(&violations, "lastName", &entity, &Value::string("Schussek"));
    Ok(())
}

#[test]
fn testArray() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let array = array([("key", entity.clone())]);

    test.metadata().add_constraint(callback_in(
        asserting(Node {
            class: Some(entity_class()),
            property: None,
            path: "[key]",
            group: "Group",
            metadata: Some(as_metadata(&test.metadata)),
            root: array.clone(),
            value: entity.clone(),
        }),
        &["Group"],
    ))?;

    let violations = test.validate(&array, None, group("Group"))?;

    assert_message(&violations, "[key]", &array, &entity);
    Ok(())
}

#[test]
fn testRecursiveArray() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let array = int_keyed(2, array([("key", entity.clone())]));

    test.metadata().add_constraint(callback_in(
        asserting(Node {
            class: Some(entity_class()),
            property: None,
            path: "[2][key]",
            group: "Group",
            metadata: Some(as_metadata(&test.metadata)),
            root: array.clone(),
            value: entity.clone(),
        }),
        &["Group"],
    ))?;

    let violations = test.validate(&array, None, group("Group"))?;

    assert_message(&violations, "[2][key]", &array, &entity);
    Ok(())
}

fn key_array(value: Value) -> PhpArray {
    let mut array = PhpArray::new();
    array.insert("key", value);
    array
}

#[test]
fn testTraversable() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let traversable = array_iterator(key_array(entity.clone()));

    test.metadata().add_constraint(callback_in(
        asserting(Node {
            class: Some(entity_class()),
            property: None,
            path: "[key]",
            group: "Group",
            metadata: Some(as_metadata(&test.metadata)),
            root: traversable.clone(),
            value: entity.clone(),
        }),
        &["Group"],
    ))?;

    let violations = test.validate(&traversable, None, group("Group"))?;

    assert_message(&violations, "[key]", &traversable, &entity);
    Ok(())
}

#[test]
fn testRecursiveTraversable() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let mut outer = PhpArray::new();
    outer.insert(2, array_iterator(key_array(entity.clone())));
    let traversable = array_iterator(outer);

    test.metadata().add_constraint(callback_in(
        asserting(Node {
            class: Some(entity_class()),
            property: None,
            path: "[2][key]",
            group: "Group",
            metadata: Some(as_metadata(&test.metadata)),
            root: traversable.clone(),
            value: entity.clone(),
        }),
        &["Group"],
    ))?;

    let violations = test.validate(&traversable, None, group("Group"))?;

    assert_message(&violations, "[2][key]", &traversable, &entity);
    Ok(())
}

#[test]
fn testReferenceClassConstraint() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let reference = new_reference();
    set(&entity, "reference", reference.clone());

    test.metadata()
        .add_property_constraint("reference", valid())?;
    test.reference_metadata().add_constraint(callback_in(
        asserting(Node {
            class: Some(reference_class()),
            property: None,
            path: "reference",
            group: "Group",
            metadata: Some(as_metadata(&test.reference_metadata)),
            root: entity.clone(),
            value: reference.clone(),
        }),
        &["Group"],
    ))?;

    let violations = test.validate(&entity, None, group("Group"))?;

    assert_message(&violations, "reference", &entity, &reference);
    Ok(())
}

#[test]
fn testReferencePropertyConstraint() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let reference = new_reference();
    set(&entity, "reference", reference.clone());
    set(&reference, "value", Value::string("Foobar"));

    test.metadata()
        .add_property_constraint("reference", valid())?;
    test.reference_metadata().add_property_constraint(
        "value",
        callback_in(
            asserting(Node {
                class: Some(reference_class()),
                property: Some("value"),
                path: "reference.value",
                group: "Group",
                metadata: Some(property_metadata(&test.reference_metadata, "value")),
                root: entity.clone(),
                value: Value::string("Foobar"),
            }),
            &["Group"],
        ),
    )?;

    let violations = test.validate(&entity, None, group("Group"))?;

    assert_message(
        &violations,
        "reference.value",
        &entity,
        &Value::string("Foobar"),
    );
    Ok(())
}

#[test]
fn testReferenceGetterConstraint() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let reference = new_reference();
    set(&entity, "reference", reference.clone());
    call(&reference, "setPrivateValue", &[Value::string("Bamboo")]);

    test.metadata()
        .add_property_constraint("reference", valid())?;
    test.reference_metadata().add_property_constraint(
        "privateValue",
        callback_in(
            asserting(Node {
                class: Some(reference_class()),
                property: Some("privateValue"),
                path: "reference.privateValue",
                group: "Group",
                metadata: Some(property_metadata(&test.reference_metadata, "privateValue")),
                root: entity.clone(),
                value: Value::string("Bamboo"),
            }),
            &["Group"],
        ),
    )?;

    let violations = test.validate(&entity, None, group("Group"))?;

    assert_message(
        &violations,
        "reference.privateValue",
        &entity,
        &Value::string("Bamboo"),
    );
    Ok(())
}

#[test]
fn testsIgnoreNullReference() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", Value::Null);

    test.metadata()
        .add_property_constraint("reference", valid())?;

    let violations = test.validate(&entity, None, None)?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testFailOnScalarReferences() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", Value::string("string"));

    test.metadata()
        .add_property_constraint("reference", valid())?;

    let result = test.validate(&entity, None, None);
    assert!(matches!(result, Err(e) if e.class == Class::NoSuchMetadata));
    Ok(())
}

#[test]
fn testArrayReference() -> TestResult {
    for constraint_method in constraint_methods() {
        let test = set_up();
        let entity = new_entity();
        let reference = new_reference();
        set(&entity, "reference", array([("key", reference.clone())]));

        constraint_method(&mut test.metadata(), "reference", valid())?;
        test.reference_metadata().add_constraint(callback_in(
            asserting(Node {
                class: Some(reference_class()),
                property: None,
                path: "reference[key]",
                group: "Group",
                metadata: Some(as_metadata(&test.reference_metadata)),
                root: entity.clone(),
                value: reference.clone(),
            }),
            &["Group"],
        ))?;

        let violations = test.validate(&entity, None, group("Group"))?;

        assert_message(&violations, "reference[key]", &entity, &reference);
    }
    Ok(())
}

#[test]
fn testRecursiveArrayReference() -> TestResult {
    for constraint_method in constraint_methods() {
        let test = set_up();
        let entity = new_entity();
        let reference = new_reference();
        set(
            &entity,
            "reference",
            int_keyed(2, array([("key", reference.clone())])),
        );

        constraint_method(&mut test.metadata(), "reference", valid())?;
        test.reference_metadata().add_constraint(callback_in(
            asserting(Node {
                class: Some(reference_class()),
                property: None,
                path: "reference[2][key]",
                group: "Group",
                metadata: Some(as_metadata(&test.reference_metadata)),
                root: entity.clone(),
                value: reference.clone(),
            }),
            &["Group"],
        ))?;

        let violations = test.validate(&entity, None, group("Group"))?;

        assert_message(&violations, "reference[2][key]", &entity, &reference);
    }
    Ok(())
}

#[test]
fn testOnlyCascadedArraysAreTraversed() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", array([("key", new_reference())]));

    test.metadata()
        .add_property_constraint("reference", callback_in(noop(), &["Group"]))?;
    test.reference_metadata()
        .add_constraint(callback_in(message_callback(), &["Group"]))?;

    let violations = test.validate(&entity, None, group("Group"))?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testArrayTraversalCannotBeDisabled() -> TestResult {
    for constraint_method in constraint_methods() {
        let test = set_up();
        let entity = new_entity();
        set(&entity, "reference", array([("key", new_reference())]));

        constraint_method(&mut test.metadata(), "reference", valid_traverse(false))?;
        test.reference_metadata()
            .add_constraint(callback(message_callback()))?;

        let violations = test.validate(&entity, None, None)?;

        assert_eq!(violations.count(), 1);
    }
    Ok(())
}

#[test]
fn testRecursiveArrayTraversalCannotBeDisabled() -> TestResult {
    for constraint_method in constraint_methods() {
        let test = set_up();
        let entity = new_entity();
        set(
            &entity,
            "reference",
            int_keyed(2, array([("key", new_reference())])),
        );

        constraint_method(&mut test.metadata(), "reference", valid_traverse(false))?;

        test.reference_metadata()
            .add_constraint(callback(message_callback()))?;

        let violations = test.validate(&entity, None, None)?;

        assert_eq!(violations.count(), 1);
    }
    Ok(())
}

#[test]
fn testIgnoreScalarsDuringArrayTraversal() -> TestResult {
    for constraint_method in constraint_methods() {
        let test = set_up();
        let entity = new_entity();
        set(
            &entity,
            "reference",
            Value::Array(PhpArray::list([Value::string("string"), Value::Int(1234)])),
        );

        constraint_method(&mut test.metadata(), "reference", valid())?;

        let violations = test.validate(&entity, None, None)?;

        assert_eq!(violations.count(), 0);
    }
    Ok(())
}

#[test]
fn testIgnoreNullDuringArrayTraversal() -> TestResult {
    for constraint_method in constraint_methods() {
        let test = set_up();
        let entity = new_entity();
        set(
            &entity,
            "reference",
            Value::Array(PhpArray::list([Value::Null])),
        );

        constraint_method(&mut test.metadata(), "reference", valid())?;

        let violations = test.validate(&entity, None, None)?;

        assert_eq!(violations.count(), 0);
    }
    Ok(())
}

#[test]
fn testTraversableReference() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let reference = new_reference();
    set(
        &entity,
        "reference",
        array_iterator(key_array(reference.clone())),
    );

    test.metadata()
        .add_property_constraint("reference", valid())?;
    test.reference_metadata().add_constraint(callback_in(
        asserting(Node {
            class: Some(reference_class()),
            property: None,
            path: "reference[key]",
            group: "Group",
            metadata: Some(as_metadata(&test.reference_metadata)),
            root: entity.clone(),
            value: reference.clone(),
        }),
        &["Group"],
    ))?;

    let violations = test.validate(&entity, None, group("Group"))?;

    assert_message(&violations, "reference[key]", &entity, &reference);
    Ok(())
}

#[test]
fn testDisableTraversableTraversal() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(
        &entity,
        "reference",
        array_iterator(key_array(new_reference())),
    );

    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(ClassMetadata::new(
            "ArrayIterator",
        )));
    test.metadata()
        .add_property_constraint("reference", valid_traverse(false))?;
    test.reference_metadata()
        .add_constraint(callback(message_callback()))?;

    let violations = test.validate(&entity, None, None)?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testMetadataMustExistIfTraversalIsDisabled() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", array_iterator(PhpArray::new()));

    test.metadata()
        .add_property_constraint("reference", valid_traverse(false))?;

    let result = test.validate(&entity, None, None);
    assert!(matches!(result, Err(e) if e.class == Class::NoSuchMetadata));
    Ok(())
}

#[test]
fn testEnableRecursiveTraversableTraversal() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let reference = new_reference();
    let mut outer = PhpArray::new();
    outer.insert(2, array_iterator(key_array(reference.clone())));
    set(&entity, "reference", array_iterator(outer));

    test.metadata()
        .add_property_constraint("reference", valid_traverse(true))?;
    test.reference_metadata().add_constraint(callback_in(
        asserting(Node {
            class: Some(reference_class()),
            property: None,
            path: "reference[2][key]",
            group: "Group",
            metadata: Some(as_metadata(&test.reference_metadata)),
            root: entity.clone(),
            value: reference.clone(),
        }),
        &["Group"],
    ))?;

    let violations = test.validate(&entity, None, group("Group"))?;

    assert_message(&violations, "reference[2][key]", &entity, &reference);
    Ok(())
}

#[test]
fn testFailOnScalarReferencesInTraversable() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", Value::string("string"));

    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(ClassMetadata::new(
            "ArrayIterator",
        )));
    test.metadata()
        .add_property_constraint("reference", valid())?;

    let result = test.validate(&array_iterator(key_array(entity)), None, None);
    assert!(matches!(result, Err(e) if e.class == Class::NoSuchMetadata));
    Ok(())
}
