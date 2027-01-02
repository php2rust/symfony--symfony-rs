//! Port of Tests/Dumper/PlantUmlDumperTest.php. The expected files of
//! `Tests/Fixtures/puml` are in the recorded assertions.
//!
//! Upstream: symfony/workflow Tests/Dumper/PlantUmlDumperTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_workflow::dumper::{DumperInterface, PlantUmlDumper};
use php2rs_rustfony_workflow::metadata::InMemoryMetadataStore;
use php2rs_rustfony_workflow::{Definition, InitialPlaces, Marking};
use rstest::rstest;

use super::check;
use crate::workflow_builder::{
    create_complex_state_machine_definition, create_complex_workflow_definition,
    create_simple_workflow_definition, create_workflow_with_same_name_transition, definition,
    transition,
};

/// `$dumper->dump($definition, $marking, ['title' => $title])`, with
/// `PHP_EOL` appended as the test does.
fn dump(
    transition_type: &str,
    definition: &Definition,
    marking: Option<&[(&str, i64)]>,
    title: &str,
) -> String {
    let dumper = PlantUmlDumper::new(transition_type).unwrap();
    let marking = marking.map(|places| Marking::from_places(places.iter().copied()).unwrap());
    dumper.dump(definition, marking.as_ref(), &php_array!["title" => title]) + "\n"
}

/// A transition with the name of a place.
fn same_name_place_and_transition() -> Definition {
    definition(
        &["draft".to_owned(), "published".to_owned()],
        vec![transition("published", ["draft"], ["published"])],
    )
}

/// `provideWorkflowDefinitionWithoutMarking()`.
#[rstest]
#[case(0, create_simple_workflow_definition(), None, "SimpleDiagram")]
#[case(1, create_complex_workflow_definition(), None, "ComplexDiagram")]
#[case(2, create_simple_workflow_definition(), Some(&[("b", 1)][..]), "SimpleDiagram")]
#[case(3, create_complex_workflow_definition(), Some(&[("c", 1), ("e", 1)][..]), "ComplexDiagram")]
#[case(
    4,
    create_workflow_with_same_name_transition(),
    None,
    "SameNameDiagram"
)]
#[case(5, same_name_place_and_transition(), None, "SameNameDiagram")]
fn testDumpWorkflowWithoutMarking(
    #[case] set: usize,
    #[case] definition: Definition,
    #[case] marking: Option<&[(&str, i64)]>,
    #[case] title: &str,
) {
    let dump = dump(
        PlantUmlDumper::WORKFLOW_TRANSITION,
        &definition,
        marking,
        title,
    );
    check(
        &format!("PlantUmlDumperTest::testDumpWorkflowWithoutMarking#{set}"),
        &dump,
    );
}

/// `provideStateMachineDefinitionWithoutMarking()`.
#[rstest]
#[case(0, None)]
#[case(1, Some(&[("c", 1), ("e", 1)][..]))]
fn testDumpStateMachineWithoutMarking(#[case] set: usize, #[case] marking: Option<&[(&str, i64)]>) {
    let definition = create_complex_state_machine_definition();
    let dump = dump(
        PlantUmlDumper::STATEMACHINE_TRANSITION,
        &definition,
        marking,
        "SimpleDiagram",
    );
    check(
        &format!("PlantUmlDumperTest::testDumpStateMachineWithoutMarking#{set}"),
        &dump,
    );
}

#[test]
fn testDumpWorkflowWithSpacesInTheStateNamesAndDescription() {
    let places_metadata =
        php_array!["place a" => php_array!["description" => "My custom\nplace description"]];
    let store = InMemoryMetadataStore::new(PhpArray::new(), places_metadata, vec![]);
    let definition = Definition::new(
        ["place a", "place b"],
        [transition("t 1", ["place a"], ["place b"])],
        InitialPlaces::None,
        Some(Arc::new(store)),
    )
    .unwrap();

    let dump = dump(
        PlantUmlDumper::WORKFLOW_TRANSITION,
        &definition,
        None,
        "SimpleDiagram",
    );
    check(
        "PlantUmlDumperTest::testDumpWorkflowWithSpacesInTheStateNamesAndDescription",
        &dump,
    );
}
