//! Port of Tests/Dumper/StateMachineGraphvizDumperTest.php.
//!
//! Upstream: symfony/workflow Tests/Dumper/StateMachineGraphvizDumperTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_workflow::dumper::{DumperInterface, StateMachineGraphvizDumper};
use php2rs_rustfony_workflow::metadata::InMemoryMetadataStore;
use php2rs_rustfony_workflow::{Definition, InitialPlaces, Marking};

use super::check;
use crate::workflow_builder::{create_complex_state_machine_definition, transition};

#[test]
fn testDumpWithoutMarking() {
    let definition = create_complex_state_machine_definition();
    let dump = StateMachineGraphvizDumper.dump(&definition, None, &PhpArray::new());
    check(
        "StateMachineGraphvizDumperTest::testDumpWithoutMarking",
        &dump,
    );
}

#[test]
fn testDumpWithMarking() {
    let definition = create_complex_state_machine_definition();
    let marking = Marking::from_places([("b", 1)]).unwrap();
    let dump = StateMachineGraphvizDumper.dump(&definition, Some(&marking), &PhpArray::new());
    check("StateMachineGraphvizDumperTest::testDumpWithMarking", &dump);
}

#[test]
fn testDumpWithMetadata() {
    let transitions = vec![
        transition("start", ["open"], ["in_progress"]),
        transition("finish", ["in_progress"], ["done"]),
    ];
    let places_metadata = php_array![
        "open" => php_array!["bg_color" => "Gold", "description" => "Initial state"],
        "done" => php_array!["bg_color" => "LimeGreen"],
    ];
    let store = InMemoryMetadataStore::new(PhpArray::new(), places_metadata, vec![]);
    let definition = Definition::new(
        ["open", "in_progress", "done"],
        transitions,
        InitialPlaces::None,
        Some(Arc::new(store)),
    )
    .unwrap();
    let dump =
        StateMachineGraphvizDumper.dump(&definition, None, &php_array!["with-metadata" => true]);
    // bg_color should not appear as text, description should be in italics
    check(
        "StateMachineGraphvizDumperTest::testDumpWithMetadata",
        &dump,
    );
}
