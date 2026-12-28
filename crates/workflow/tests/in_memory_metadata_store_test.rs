//! Port of Tests/Metadata/InMemoryMetadataStoreTest.php.
//!
//! Upstream: symfony/workflow Tests/Metadata/InMemoryMetadataStoreTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_workflow::Transition;
use php2rs_rustfony_workflow::metadata::{
    InMemoryMetadataStore, MetadataStoreInterface, MetadataSubject,
};
use rstest::{fixture, rstest};

struct Setup {
    store: InMemoryMetadataStore,
    transition: Arc<Transition>,
}

/// `setUp()`.
#[fixture]
fn setup() -> Setup {
    let transition =
        Arc::new(Transition::new("transition_1", Vec::<&str>::new(), Vec::<&str>::new()).unwrap());
    let store = InMemoryMetadataStore::new(
        php_array!["title" => "workflow title"],
        php_array!["place_a" => php_array!["title" => "place_a title"]],
        vec![(
            transition.clone(),
            php_array!["title" => "transition_1 title"],
        )],
    );
    Setup { store, transition }
}

fn other_transition() -> Arc<Transition> {
    Arc::new(Transition::new("transition_2", Vec::<&str>::new(), Vec::<&str>::new()).unwrap())
}

fn title(bag: &PhpArray) -> Option<Value> {
    bag.get(&Key::from("title")).cloned()
}

#[rstest]
fn testGetWorkflowMetadata(setup: Setup) {
    assert_eq!(
        title(&setup.store.get_workflow_metadata()),
        Some(Value::string("workflow title"))
    );
}

#[rstest]
fn testGetUnexistingPlaceMetadata(setup: Setup) {
    assert_eq!(setup.store.get_place_metadata("place_b"), PhpArray::new());
}

#[rstest]
fn testGetExistingPlaceMetadata(setup: Setup) {
    assert_eq!(
        title(&setup.store.get_place_metadata("place_a")),
        Some(Value::string("place_a title"))
    );
}

#[rstest]
fn testGetUnexistingTransitionMetadata(setup: Setup) {
    assert_eq!(
        setup.store.get_transition_metadata(&other_transition()),
        PhpArray::new()
    );
}

#[rstest]
fn testGetExistingTransitionMetadata(setup: Setup) {
    assert_eq!(
        title(&setup.store.get_transition_metadata(&setup.transition)),
        Some(Value::string("transition_1 title"))
    );
}

#[rstest]
fn testGetMetadata(setup: Setup) {
    let store = &setup.store;
    let other = other_transition();
    assert_eq!(
        vec![
            store.get_metadata("title", MetadataSubject::Workflow),
            store.get_metadata("description", MetadataSubject::Workflow),
            store.get_metadata("title", MetadataSubject::Place("place_a")),
            store.get_metadata("description", MetadataSubject::Place("place_a")),
            store.get_metadata("description", MetadataSubject::Place("place_b")),
            store.get_metadata("title", MetadataSubject::Transition(&setup.transition)),
            store.get_metadata(
                "description",
                MetadataSubject::Transition(&setup.transition)
            ),
            store.get_metadata("description", MetadataSubject::Transition(&other)),
        ],
        vec![
            Value::string("workflow title"),
            Value::Null,
            Value::string("place_a title"),
            Value::Null,
            Value::Null,
            Value::string("transition_1 title"),
            Value::Null,
            Value::Null,
        ]
    );
}
