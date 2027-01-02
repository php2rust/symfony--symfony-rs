//! Port of Tests/DefinitionBuilderTest.php.
//!
//! Upstream: symfony/workflow Tests/DefinitionBuilderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_workflow::metadata::{InMemoryMetadataStore, MetadataStoreInterface};
use php2rs_rustfony_workflow::{DefinitionBuilder, InitialPlaces};
use rstest::rstest;

use crate::workflow_builder::{range, transition};

#[test]
fn testSetInitialPlaces() {
    let mut builder = DefinitionBuilder::new(["a", "b"], []);
    builder.set_initial_places("b");
    let definition = builder.build().unwrap();
    assert_eq!(definition.get_initial_places(), ["b"]);
}

#[rstest]
#[case("draft".into(), &["draft"])]
#[case(vec!["draft", "copyedit"].into(), &["draft", "copyedit"])]
fn testSetInitialPlacesBeforeAddingPlaces(
    #[case] initial_places: InitialPlaces,
    #[case] expected: &[&str],
) {
    let mut builder = DefinitionBuilder::default();
    builder.set_initial_places(initial_places);
    builder.add_places(["review", "draft", "copyedit"]);
    let definition = builder.build().unwrap();
    assert_eq!(expected, definition.get_initial_places());
}

#[test]
fn testAddTransition() {
    let places = range('a', 'b');
    let first = transition("name0", [places[0].as_str()], [places[1].as_str()]);
    let second = transition("name1", [places[0].as_str()], [places[1].as_str()]);
    let mut builder = DefinitionBuilder::new(&places, [first.clone()]);
    builder.add_transition(second.clone());
    let definition = builder.build().unwrap();
    let transitions = definition.get_transitions();
    assert_eq!(
        (
            transitions.len(),
            Arc::ptr_eq(&first, &transitions[0]),
            Arc::ptr_eq(&second, &transitions[1])
        ),
        (2, true, true)
    );
}

#[test]
fn testAddPlace() {
    let mut builder = DefinitionBuilder::new(["a"], []);
    builder.add_place("b");
    let definition = builder.build().unwrap();
    let places = definition.get_places();
    assert_eq!(
        (
            places.len(),
            places.get(&Key::from("a")).cloned(),
            places.get(&Key::from("b")).cloned()
        ),
        (2, Some(Value::string("a")), Some(Value::string("b")))
    );
}

#[test]
fn testSetMetadataStore() {
    let mut builder = DefinitionBuilder::new(["a"], []);
    let metadata_store: Arc<dyn MetadataStoreInterface> =
        Arc::new(InMemoryMetadataStore::default());
    builder.set_metadata_store(metadata_store.clone());
    let definition = builder.build().unwrap();
    assert!(Arc::ptr_eq(
        &metadata_store,
        definition.get_metadata_store()
    ));
}
