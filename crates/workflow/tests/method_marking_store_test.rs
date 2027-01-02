//! Port of Tests/MarkingStore/MethodMarkingStoreTest.php.
//!
//! Upstream: symfony/workflow Tests/MarkingStore/MethodMarkingStoreTest.php

use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_workflow::Marking;
use php2rs_rustfony_workflow::marking_store::{MarkingStoreInterface, MethodMarkingStore};

use crate::fixtures::{
    Subject, child_inheriting_property, enums, places_array, subject_with_enum,
    subject_with_optional_enum, subject_with_type, test_enum, value_object,
};

fn store(single_state: bool) -> MethodMarkingStore {
    MethodMarkingStore::new(single_state, "marking")
}

#[test]
fn testGetSetMarkingWithMultipleState() {
    let subject = Subject::new();
    let marking_store = store(false);
    let mut marking = marking_store.get_marking(&subject.object()).unwrap();
    assert_eq!(marking.get_places().len(), 0);

    marking.mark("first_place");
    marking_store
        .set_marking(&subject.object(), &marking, &php_array!["foo" => "bar"])
        .unwrap();
    let marking2 = marking_store.get_marking(&subject.object()).unwrap();

    assert_eq!(
        (subject.get_marking(), subject.get_context(), marking2),
        (
            Value::Array(places_array(&[("first_place", 1)])),
            Value::Array(php_array!["foo" => "bar"]),
            marking
        )
    );
}

#[test]
fn testGetSetMarkingWithSingleState() {
    let subject = Subject::new();
    let marking_store = store(true);
    let mut marking = marking_store.get_marking(&subject.object()).unwrap();
    assert_eq!(marking.get_places().len(), 0);

    marking.mark("first_place");
    marking_store
        .set_marking(&subject.object(), &marking, &php_array!["foo" => "bar"])
        .unwrap();
    let marking2 = marking_store.get_marking(&subject.object()).unwrap();

    assert_eq!(
        (subject.get_marking(), subject.get_context(), marking2),
        (
            Value::string("first_place"),
            Value::Array(php_array!["foo" => "bar"]),
            marking
        )
    );
}

#[test]
fn testGetSetMarkingWithSingleStateAndAlmostEmptyPlaceName() {
    let subject = Subject::with(Value::Int(0));
    let marking = store(true).get_marking(&subject.object()).unwrap();
    assert_eq!(marking.get_places().len(), 1);
}

#[test]
fn testGetMarkingWithValueObject() {
    let subject = Subject::with(value_object("first_place"));
    let marking = store(true).get_marking(&subject.object()).unwrap();
    assert_eq!(
        (
            marking.get_places().len(),
            subject
                .get_marking()
                .as_object()
                .and_then(|o| o.to_php_string())
        ),
        (1, Some("first_place".into()))
    );
}

#[test]
fn testGetMarkingWithBackedEnum() {
    let subject = subject_with_enum(test_enum("Foo"));
    let object: Object = subject.clone();
    let marking_store = MethodMarkingStore::new(true, "marking").with_enums(enums());
    let mut marking = marking_store.get_marking(&object).unwrap();
    assert_eq!(marking.get_places(), places_array(&[("foo", 1)]));

    marking.mark("bar");
    marking.unmark("foo").unwrap();
    marking_store
        .set_marking(&object, &marking, &PhpArray::new())
        .unwrap();
    assert_eq!(subject.get("marking"), test_enum("Bar"));
}

#[test]
fn testSetMarkingWithOptionalBackedEnumParameter() {
    let subject = subject_with_optional_enum(test_enum("Foo"));
    let object: Object = subject.clone();
    let marking_store = MethodMarkingStore::new(true, "marking").with_enums(enums());
    let mut marking = marking_store.get_marking(&object).unwrap();
    marking.mark("bar");
    marking.unmark("foo").unwrap();
    marking_store
        .set_marking(&object, &marking, &PhpArray::new())
        .unwrap();
    assert_eq!(subject.get("marking"), test_enum("Bar"));
}

#[test]
fn testGetMarkingWithUninitializedProperty() {
    let subject: Object = subject_with_type();
    let marking = store(true).get_marking(&subject).unwrap();
    assert_eq!(marking.get_places().len(), 0);
}

#[test]
fn testGetMarkingWithUninitializedProperty2() {
    let subject: Object = subject_with_type();
    let error = MethodMarkingStore::new(true, "marking2")
        .get_marking(&subject)
        .unwrap_err();
    assert_eq!(
        (error.is_a("Error"), error.message()),
        (
            true,
            "Typed property Symfony\\Component\\Workflow\\Tests\\MarkingStore\\SubjectWithType::$marking must not be accessed before initialization"
        )
    );
}

#[test]
fn testGetMarkingWithUninitializedPropertyInheritance() {
    let subject: Object = child_inheriting_property();
    let marking = MethodMarkingStore::new(true, "place")
        .get_marking(&subject)
        .unwrap();
    assert_eq!(marking.get_places().len(), 0);
}

#[test]
fn testGetMarkingWithSameSubjectMultipleTimes() {
    let subjects =
        ["first_place", "second_place", "third_place"].map(|p| Subject::with(Value::string(p)));
    let marking_store = store(true);
    let markings: Vec<PhpArray> = subjects
        .iter()
        .map(|s| marking_store.get_marking(&s.object()).unwrap().get_places())
        .collect();
    assert_eq!(
        markings,
        vec![
            places_array(&[("first_place", 1)]),
            places_array(&[("second_place", 1)]),
            places_array(&[("third_place", 1)]),
        ]
    );
}

/// Marks `places` on the subject's marking and stores it with `context`.
fn mark(
    marking_store: &MethodMarkingStore,
    subject: &Subject,
    places: &[&str],
    context: &PhpArray,
) {
    let mut marking: Marking = marking_store.get_marking(&subject.object()).unwrap();
    for place in places {
        marking.mark(place);
    }
    marking_store
        .set_marking(&subject.object(), &marking, context)
        .unwrap();
}

#[test]
fn testSetMarkingWithMultipleSubjectsSharingCachedSetter() {
    let subjects = [Subject::new(), Subject::new(), Subject::new()];
    let marking_store = store(true);
    mark(
        &marking_store,
        &subjects[0],
        &["place1"],
        &php_array!["context1" => "value1"],
    );
    mark(
        &marking_store,
        &subjects[1],
        &["place2"],
        &php_array!["context2" => "value2"],
    );
    mark(
        &marking_store,
        &subjects[2],
        &["place3"],
        &php_array!["context3" => "value3"],
    );

    let state: Vec<(Value, Value)> = subjects
        .iter()
        .map(|s| (s.get_marking(), s.get_context()))
        .collect();
    assert_eq!(
        state,
        vec![
            (
                Value::string("place1"),
                Value::Array(php_array!["context1" => "value1"])
            ),
            (
                Value::string("place2"),
                Value::Array(php_array!["context2" => "value2"])
            ),
            (
                Value::string("place3"),
                Value::Array(php_array!["context3" => "value3"])
            ),
        ]
    );
}

#[test]
fn testSetMarkingWithMultipleSubjectsSharingCachedSetterMultipleState() {
    let subjects = [Subject::new(), Subject::new()];
    let marking_store = store(false);
    mark(
        &marking_store,
        &subjects[0],
        &["place1", "place2"],
        &php_array!["context1" => "value1"],
    );
    mark(
        &marking_store,
        &subjects[1],
        &["place3"],
        &php_array!["context2" => "value2"],
    );

    let state: Vec<(Value, Value)> = subjects
        .iter()
        .map(|s| (s.get_marking(), s.get_context()))
        .collect();
    assert_eq!(
        state,
        vec![
            (
                Value::Array(places_array(&[("place1", 1), ("place2", 1)])),
                Value::Array(php_array!["context1" => "value1"])
            ),
            (
                Value::Array(places_array(&[("place3", 1)])),
                Value::Array(php_array!["context2" => "value2"])
            ),
        ]
    );
}
