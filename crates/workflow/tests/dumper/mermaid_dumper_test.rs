//! Port of Tests/Dumper/MermaidDumperTest.php.
//!
//! Upstream: symfony/workflow Tests/Dumper/MermaidDumperTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_workflow::dumper::{DumperInterface, MermaidDumper};
use php2rs_rustfony_workflow::metadata::InMemoryMetadataStore;
use php2rs_rustfony_workflow::{Definition, DefinitionBuilder, InitialPlaces, Marking};
use rstest::rstest;

use super::check;
use crate::workflow_builder::{
    create_complex_state_machine_definition, create_complex_workflow_definition,
    create_simple_workflow_definition, create_workflow_with_same_name_transition, transition,
};

fn dumper(transition_type: &str) -> MermaidDumper {
    MermaidDumper::new(transition_type, MermaidDumper::DIRECTION_LEFT_TO_RIGHT).unwrap()
}

/// The last definition of `provideWorkflowDefinitionWithoutMarking()`.
fn create_workflow_with_a_colored_transition() -> Definition {
    let colored = transition("t1", ["a"], ["b", "c"]);
    let store = InMemoryMetadataStore::new(
        PhpArray::new(),
        PhpArray::new(),
        vec![(colored.clone(), php_array!["color" => "Red"])],
    );
    let mut builder = DefinitionBuilder::default();
    builder.add_places(["a", "b", "c"]);
    builder.add_transitions([colored, transition("t2", ["b"], ["c"])]);
    builder.set_metadata_store(Arc::new(store));
    builder.build().unwrap()
}

/// `provideWorkflowDefinitionWithoutMarking()`.
#[rstest]
#[case(0, create_complex_workflow_definition())]
#[case(1, create_workflow_with_same_name_transition())]
#[case(2, create_simple_workflow_definition())]
#[case(3, create_workflow_with_a_colored_transition())]
fn testDumpWithoutMarking(#[case] set: usize, #[case] definition: Definition) {
    let dump =
        dumper(MermaidDumper::TRANSITION_TYPE_WORKFLOW).dump(&definition, None, &PhpArray::new());
    check(
        &format!("MermaidDumperTest::testDumpWithoutMarking#{set}"),
        &dump,
    );
}

/// `provideWorkflowWithReservedWords()`.
#[test]
fn testDumpWithReservedWordsAsPlacenames() {
    let mut builder = DefinitionBuilder::default();
    builder.add_places(["start", "subgraph", "end", "finish"]);
    builder.add_transitions([
        transition("t0", ["start", "subgraph"], ["end"]),
        transition("t1", ["end"], ["finish"]),
    ]);
    let definition = builder.build().unwrap();

    let dump =
        dumper(MermaidDumper::TRANSITION_TYPE_WORKFLOW).dump(&definition, None, &PhpArray::new());
    check(
        "MermaidDumperTest::testDumpWithReservedWordsAsPlacenames#0",
        &dump,
    );
}

/// `provideStateMachine()`.
#[test]
fn testDumpAsStateMachine() {
    let definition = create_complex_state_machine_definition();
    let dump = dumper(MermaidDumper::TRANSITION_TYPE_STATEMACHINE).dump(
        &definition,
        None,
        &PhpArray::new(),
    );
    check("MermaidDumperTest::testDumpAsStateMachine#0", &dump);
}

/// `provideWorkflowWithMarking()`.
#[test]
fn testDumpWorkflowWithMarking() {
    let mut marking = Marking::new();
    marking.mark("b");
    marking.mark("c");

    let dump = dumper(MermaidDumper::TRANSITION_TYPE_WORKFLOW).dump(
        &create_simple_workflow_definition(),
        Some(&marking),
        &PhpArray::new(),
    );
    check("MermaidDumperTest::testDumpWorkflowWithMarking#0", &dump);
}

#[test]
fn testLabelCannotEndItsOwnNode() {
    let definition = Definition::new(
        ["start", "a#quot;]-->EVIL[x"],
        [transition("go", ["start"], ["a#quot;]-->EVIL[x"])],
        InitialPlaces::None,
        None,
    )
    .unwrap();
    let dump = dumper(MermaidDumper::TRANSITION_TYPE_STATEMACHINE).dump(
        &definition,
        None,
        &PhpArray::new(),
    );
    check("MermaidDumperTest::testLabelCannotEndItsOwnNode", &dump);
}
