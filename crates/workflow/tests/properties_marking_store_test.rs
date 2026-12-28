//! Port of Tests/MarkingStore/PropertiesMarkingStoreTest.php.
//!
//! Upstream: symfony/workflow Tests/MarkingStore/PropertiesMarkingStoreTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_workflow::marking_store::{MarkingStoreInterface, MethodMarkingStore};

use crate::fixtures::{TestObject, places_array, subject_with_properties, value_object};

fn object(subject: &Arc<TestObject>) -> Object {
    subject.clone()
}

#[test]
fn testGetSetMarkingWithMultipleState() {
    let subject = subject_with_properties();
    let marking_store = MethodMarkingStore::new(false, "marking");
    let mut marking = marking_store.get_marking(&object(&subject)).unwrap();
    assert_eq!(marking.get_places().len(), 0);

    marking.mark("first_place");
    marking_store
        .set_marking(&object(&subject), &marking, &php_array!["foo" => "bar"])
        .unwrap();
    let marking2 = marking_store.get_marking(&object(&subject)).unwrap();

    assert_eq!(
        (subject.get("marking"), marking2),
        (Value::Array(places_array(&[("first_place", 1)])), marking)
    );
}

#[test]
fn testGetSetMarkingWithSingleState() {
    let subject = subject_with_properties();
    // `new MethodMarkingStore(true, 'place', 'placeContext')`: the third
    // argument is more than the constructor takes, so PHP ignores it.
    let marking_store = MethodMarkingStore::new(true, "place");
    let mut marking = marking_store.get_marking(&object(&subject)).unwrap();
    assert_eq!(marking.get_places().len(), 0);

    marking.mark("first_place");
    marking_store
        .set_marking(&object(&subject), &marking, &php_array!["foo" => "bar"])
        .unwrap();
    let marking2 = marking_store.get_marking(&object(&subject)).unwrap();

    assert_eq!(
        (subject.get("place"), marking2),
        (Value::string("first_place"), marking)
    );
}

#[test]
fn testGetSetMarkingWithSingleStateAndAlmostEmptyPlaceName() {
    let subject = subject_with_properties();
    engine::write_property(&object(&subject), "place", Value::Int(0)).unwrap();
    let marking = MethodMarkingStore::new(true, "place")
        .get_marking(&object(&subject))
        .unwrap();
    assert_eq!(marking.get_places().len(), 1);
}

#[test]
fn testGetMarkingWithValueObject() {
    let subject = subject_with_properties();
    engine::write_property(&object(&subject), "place", value_object("first_place")).unwrap();
    let marking = MethodMarkingStore::new(true, "place")
        .get_marking(&object(&subject))
        .unwrap();
    assert_eq!(
        (marking.get_places().len(), subject.get("place")),
        (1, Value::string("first_place"))
    );
}

#[test]
fn testGetMarkingWithUninitializedProperty() {
    let subject = subject_with_properties();
    let marking = MethodMarkingStore::new(true, "place")
        .get_marking(&object(&subject))
        .unwrap();
    assert_eq!(marking.get_places().len(), 0);
}

/// Marks `place` on the subject's marking and stores it with `context`.
fn mark(
    marking_store: &MethodMarkingStore,
    subject: &Arc<TestObject>,
    place: &str,
    context: &PhpArray,
) {
    let mut marking = marking_store.get_marking(&object(subject)).unwrap();
    marking.mark(place);
    marking_store
        .set_marking(&object(subject), &marking, context)
        .unwrap();
}

#[test]
fn testSetMarkingWithMultipleSubjectsSharingCachedSetter() {
    let subjects = [
        subject_with_properties(),
        subject_with_properties(),
        subject_with_properties(),
    ];
    let marking_store = MethodMarkingStore::new(false, "marking");
    mark(
        &marking_store,
        &subjects[0],
        "place1",
        &php_array!["context1" => "value1"],
    );
    mark(
        &marking_store,
        &subjects[1],
        "place2",
        &php_array!["context2" => "value2"],
    );
    mark(
        &marking_store,
        &subjects[2],
        "place3",
        &php_array!["context3" => "value3"],
    );

    let markings: Vec<Value> = subjects.iter().map(|s| s.get("marking")).collect();
    assert_eq!(
        markings,
        vec![
            Value::Array(places_array(&[("place1", 1)])),
            Value::Array(places_array(&[("place2", 1)])),
            Value::Array(places_array(&[("place3", 1)])),
        ]
    );
}

#[test]
fn testSetMarkingWithMultipleSubjectsSharingCachedSetterSingleState() {
    let subjects = [subject_with_properties(), subject_with_properties()];
    let marking_store = MethodMarkingStore::new(true, "place");
    mark(
        &marking_store,
        &subjects[0],
        "place1",
        &php_array!["context1" => "value1"],
    );
    mark(
        &marking_store,
        &subjects[1],
        "place2",
        &php_array!["context2" => "value2"],
    );

    let places: Vec<Value> = subjects.iter().map(|s| s.get("place")).collect();
    assert_eq!(
        places,
        vec![Value::string("place1"), Value::string("place2")]
    );
}
