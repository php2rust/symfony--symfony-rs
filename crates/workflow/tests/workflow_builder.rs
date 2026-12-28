//! Port of Tests/WorkflowBuilderTrait.php: the definitions the tests
//! share.
//!
//! Upstream: symfony/workflow Tests/WorkflowBuilderTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_workflow::metadata::InMemoryMetadataStore;
use php2rs_rustfony_workflow::{ArcArg, Definition, InitialPlaces, Transition};

/// `new Transition($name, $froms, $tos)`.
pub fn transition<F: Into<ArcArg>, T: Into<ArcArg>>(
    name: &str,
    froms: impl IntoIterator<Item = F>,
    tos: impl IntoIterator<Item = T>,
) -> Arc<Transition> {
    Arc::new(Transition::new(name, froms, tos).unwrap())
}

/// `range($from, $to)` of letters.
pub fn range(from: char, to: char) -> Vec<String> {
    (from..=to).map(String::from).collect()
}

pub fn definition(places: &[String], transitions: Vec<Arc<Transition>>) -> Definition {
    Definition::new(places, transitions, InitialPlaces::None, None).unwrap()
}

fn metadata(entries: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, Value::string(*value));
    }
    array
}

pub fn create_complex_workflow_definition() -> Definition {
    let t3 = transition("t3", ["d"], ["e"]);
    let transitions = vec![
        transition("t1", ["a"], ["b", "c"]),
        transition("t2", ["b", "c"], ["d"]),
        t3.clone(),
        transition("t4", ["d"], ["f"]),
        transition("t5", ["e"], ["g"]),
        transition("t6", ["f"], ["g"]),
    ];
    let store = InMemoryMetadataStore::new(
        PhpArray::new(),
        PhpArray::new(),
        vec![(
            t3,
            metadata(&[
                ("label", "My custom transition label 1"),
                ("color", "Red"),
                ("arrow_color", "Green"),
            ]),
        )],
    );
    Definition::new(
        range('a', 'g'),
        transitions,
        InitialPlaces::None,
        Some(Arc::new(store)),
    )
    .unwrap()
}

pub fn create_simple_workflow_definition() -> Definition {
    let t1 = transition("t1", ["a"], ["b"]);
    let t2 = transition("t2", ["b"], ["c"]);
    let places = php_array![
        "c" => php_array![
            "bg_color" => "DeepSkyBlue",
            "description" => "My custom place description",
        ],
    ];
    let store = InMemoryMetadataStore::new(
        PhpArray::new(),
        places,
        vec![
            (
                t1.clone(),
                metadata(&[
                    ("label", "My custom transition label 2"),
                    ("color", "Grey"),
                    ("arrow_color", "Purple"),
                ]),
            ),
            (t2.clone(), metadata(&[("arrow_color", "Pink")])),
        ],
    );
    Definition::new(
        range('a', 'c'),
        vec![t1, t2],
        InitialPlaces::None,
        Some(Arc::new(store)),
    )
    .unwrap()
}

pub fn create_workflow_with_same_name_transition() -> Definition {
    definition(
        &range('a', 'c'),
        vec![
            transition("a_to_bc", ["a"], ["b", "c"]),
            transition("b_to_c", ["b"], ["c"]),
            transition("to_a", ["b"], ["a"]),
            transition("to_a", ["c"], ["a"]),
        ],
    )
}

pub fn create_complex_state_machine_definition() -> Definition {
    let t1_d = transition("t1", ["d"], ["b"]);
    let t2 = transition("t2", ["b"], ["c"]);
    let transitions = vec![
        transition("t1", ["a"], ["b"]),
        t1_d.clone(),
        t2.clone(),
        transition("t3", ["b"], ["d"]),
    ];
    let store = InMemoryMetadataStore::new(
        PhpArray::new(),
        PhpArray::new(),
        vec![
            (
                t1_d,
                metadata(&[
                    ("label", "My custom transition\nlabel 3"),
                    ("color", "Grey"),
                    ("arrow_color", "Red"),
                ]),
            ),
            (t2, metadata(&[("arrow_color", "Blue")])),
        ],
    );
    let places = ["a", "b", "c", "d"];
    Definition::new(
        places,
        transitions,
        InitialPlaces::None,
        Some(Arc::new(store)),
    )
    .unwrap()
}

pub fn create_workflow_with_same_name_back_transition() -> Definition {
    definition(
        &range('a', 'c'),
        vec![
            transition("a_to_bc", ["a"], ["b", "c"]),
            transition("back1", ["b"], ["a"]),
            transition("back1", ["c"], ["b"]),
            transition("back2", ["c"], ["b"]),
            transition("back2", ["b"], ["a"]),
            transition("c_to_cb", ["c"], ["b", "c"]),
        ],
    )
}

pub fn create_workflow_with_metadata_edge_cases() -> Definition {
    let t3 = transition("t3", ["c"], ["d"]);
    let transitions = vec![
        transition("t1", ["a"], ["b"]),
        transition("t2", ["b"], ["c"]),
        t3.clone(),
    ];
    let places = php_array![
        // bg_color only, no description
        "b" => php_array!["bg_color" => "Orange"],
        // description only, no bg_color
        "c" => php_array!["description" => "A <bold> description with \"special\" chars & entities"],
        // multiline description with bg_color
        "d" => php_array!["bg_color" => "Lime", "description" => "First line\nSecond line"],
    ];
    let store = InMemoryMetadataStore::new(
        PhpArray::new(),
        places,
        vec![(
            t3,
            metadata(&[
                ("bg_color", "LightCoral"),
                ("description", "Transition description"),
            ]),
        )],
    );
    Definition::new(
        range('a', 'd'),
        transitions,
        InitialPlaces::None,
        Some(Arc::new(store)),
    )
    .unwrap()
}
