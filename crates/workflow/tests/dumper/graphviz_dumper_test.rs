//! Port of Tests/Dumper/GraphvizDumperTest.php.
//!
//! Upstream: symfony/workflow Tests/Dumper/GraphvizDumperTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_workflow::dumper::{DumperInterface, GraphvizDumper};
use php2rs_rustfony_workflow::metadata::InMemoryMetadataStore;
use php2rs_rustfony_workflow::{Definition, InitialPlaces, Marking};
use rstest::rstest;

use super::{check, check_part, recorded};
use crate::fixtures::value_object;
use crate::workflow_builder::{
    create_complex_workflow_definition, create_simple_workflow_definition,
    create_workflow_with_metadata_edge_cases, transition,
};

fn with_metadata(with_metadata: bool) -> PhpArray {
    php_array!["with-metadata" => with_metadata]
}

/// `provideWorkflowDefinitionWithoutMarking()`.
#[rstest]
#[case(0, create_complex_workflow_definition(), false)]
#[case(1, create_simple_workflow_definition(), false)]
#[case(2, create_complex_workflow_definition(), true)]
#[case(3, create_simple_workflow_definition(), true)]
fn testDumpWithoutMarking(
    #[case] set: usize,
    #[case] definition: Definition,
    #[case] metadata: bool,
) {
    let dump = GraphvizDumper.dump(&definition, None, &with_metadata(metadata));
    check(
        &format!("GraphvizDumperTest::testDumpWithoutMarking#{set}"),
        &dump,
    );
}

/// `provideWorkflowDefinitionWithMarking()`.
#[rstest]
#[case(0, create_complex_workflow_definition(), &[("b", 1)], false)]
#[case(1, create_simple_workflow_definition(), &[("c", 1), ("d", 1)], false)]
#[case(2, create_complex_workflow_definition(), &[("b", 1)], true)]
#[case(3, create_simple_workflow_definition(), &[("c", 1), ("d", 1)], true)]
fn testDumpWithMarking(
    #[case] set: usize,
    #[case] definition: Definition,
    #[case] places: &[(&str, i64)],
    #[case] metadata: bool,
) {
    let marking = Marking::from_places(places.iter().copied()).unwrap();
    let dump = GraphvizDumper.dump(&definition, Some(&marking), &with_metadata(metadata));
    check(
        &format!("GraphvizDumperTest::testDumpWithMarking#{set}"),
        &dump,
    );
}

/// `new Definition(['a', 'b'], [$t1], null, $store)` with metadata for
/// the transition `t1` (from `a` to `b`).
fn definition_a_b(
    workflow: PhpArray,
    places: PhpArray,
    transition_metadata: Option<PhpArray>,
) -> Definition {
    let t1 = transition("t1", ["a"], ["b"]);
    let transitions = transition_metadata.map_or_else(Vec::new, |m| vec![(t1.clone(), m)]);
    let store = InMemoryMetadataStore::new(workflow, places, transitions);
    Definition::new(["a", "b"], [t1], InitialPlaces::None, Some(Arc::new(store))).unwrap()
}

#[test]
fn testDumpEscapesSpecialCharactersInHtmlLabels() {
    let definition = definition_a_b(
        PhpArray::new(),
        php_array!["a" => php_array!["label" => "A & B <tag>", "description" => "has \"quotes\" & <html>"]],
        Some(php_array!["label" => "Run <script>alert(1)</script>", "note" => "a > b & c < d"]),
    );
    let dump = GraphvizDumper.dump(
        &definition,
        None,
        &php_array!["with-metadata" => true, "label" => "Title with <b>bold</b> & \"quotes\""],
    );
    check(
        "GraphvizDumperTest::testDumpEscapesSpecialCharactersInHtmlLabels",
        &dump,
    );
}

#[test]
fn testDumpEscapesBackslashesInHtmlLabels() {
    let definition = definition_a_b(
        php_array!["class" => "App\\Workflow\\Order"],
        php_array!["a" => php_array!["label" => "App\\Place"]],
        Some(php_array!["step" => "App\\Workflow\\NotifyCustomer"]),
    );
    let dump = GraphvizDumper.dump(
        &definition,
        None,
        &php_array!["with-metadata" => true, "label" => "App\\Title"],
    );
    check(
        "GraphvizDumperTest::testDumpEscapesBackslashesInHtmlLabels",
        &dump,
    );
}

#[test]
fn testDumpFiltersWorkflowLevelMetadata() {
    let definition = definition_a_b(
        php_array!["bg_color" => "Pink", "description" => "Workflow description", "extra" => "value"],
        PhpArray::new(),
        None,
    );
    let test = "GraphvizDumperTest::testDumpFiltersWorkflowLevelMetadata";
    // Three assertions on each of the two dumps.
    let assertions = recorded(test);
    assert_eq!(assertions.len(), 6);

    let dump = GraphvizDumper.dump(&definition, None, &with_metadata(true));
    check_part(test, &assertions[..3], &dump);

    let dump = GraphvizDumper.dump(
        &definition,
        None,
        &php_array!["with-metadata" => true, "label" => "Title"],
    );
    check_part(test, &assertions[3..], &dump);
}

#[test]
fn testDumpWithListenersFoldsListenersIntoTransitionMetadata() {
    let definition = definition_a_b(PhpArray::new(), PhpArray::new(), None);
    let listeners = php_array![
        "transition__0" => php_array![
            "workflow.wf.transition.t1" => php_array![
                php_array!["title" => "App\\Listener\\OnTransition::__invoke()", "file" => Value::Null],
            ],
            "workflow.wf.guard.t1" => php_array![
                php_array![
                    "title" => "GuardListener",
                    "file" => Value::Null,
                    "guardExpressions" => php_array!["is_granted(\"ROLE_USER\")"],
                ],
            ],
        ],
    ];
    let dump = GraphvizDumper.dump(&definition, None, &php_array!["listeners" => listeners]);
    check(
        "GraphvizDumperTest::testDumpWithListenersFoldsListenersIntoTransitionMetadata",
        &dump,
    );
}

#[test]
fn testDumpCoercesNonStringMetadataValuesInHtmlLabels() {
    let definition = definition_a_b(
        PhpArray::new(),
        PhpArray::new(),
        Some(php_array![
            "count" => 42,
            "ratio" => 1.5,
            "tags" => php_array!["x", "y"],
            "empty" => Value::Null,
        ]),
    );
    let dump = GraphvizDumper.dump(&definition, None, &with_metadata(true));
    check(
        "GraphvizDumperTest::testDumpCoercesNonStringMetadataValuesInHtmlLabels",
        &dump,
    );
}

#[test]
fn testDumpWithMetadataEdgeCases() {
    let dump = GraphvizDumper.dump(
        &create_workflow_with_metadata_edge_cases(),
        None,
        &with_metadata(true),
    );
    check("GraphvizDumperTest::testDumpWithMetadataEdgeCases", &dump);
}

/// `provideMetadataValues()`.
#[rstest]
#[case::string("string", "Editors".into())]
#[case::integer("integer", 42.into())]
#[case::float("float", 1.5.into())]
#[case::true_("true", true.into())]
#[case::false_("false", false.into())]
#[case::stringable("stringable", value_object("A & B"))]
#[case::null("null", Value::Null)]
#[case::list("list", Value::Array(php_array!["ROLE_A", "ROLE_B"]))]
#[case::empty_list("empty list", Value::Array(PhpArray::new()))]
#[case::map("map", Value::Array(php_array!["path" => "a/é", "tag" => "<b>"]))]
#[case::object("object", Value::Object(Arc::new(StdClass::from_array(php_array!["max" => 3]))))]
fn testDumpMetadataValueTypes(#[case] set: &str, #[case] value: Value) {
    let metadata = php_array!["value" => value];
    let definition = definition_a_b(
        metadata.clone(),
        php_array!["a" => metadata.clone()],
        Some(metadata),
    );
    let dump = GraphvizDumper.dump(&definition, None, &with_metadata(true));
    check(
        &format!("GraphvizDumperTest::testDumpMetadataValueTypes#{set}"),
        &dump,
    );
}
