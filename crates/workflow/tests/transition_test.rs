//! Port of Tests/TransitionTest.php.
//!
//! Upstream: symfony/workflow Tests/TransitionTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_workflow::{Arc, ArcArg, Transition};
use rstest::rstest;

fn place(name: &str) -> Vec<ArcArg> {
    vec![ArcArg::from(name)]
}

fn arc(name: &str) -> Vec<ArcArg> {
    vec![ArcArg::from(Arc::new(name, 1).unwrap())]
}

/// `provideConstructorTests()`: a plain string and an array of strings
/// are both place names here.
#[rstest]
#[case::plain_strings(place("a"), place("b"))]
#[case::array_of_strings(place("a"), place("b"))]
#[case::array_of_arcs(arc("a"), arc("b"))]
fn testConstructor(#[case] froms: Vec<ArcArg>, #[case] tos: Vec<ArcArg>) {
    let transition = Transition::new("name", froms, tos).unwrap();
    assert_eq!(
        (
            transition.get_name(),
            transition.froms().to_vec(),
            transition.tos().to_vec()
        ),
        (
            "name",
            vec![Arc::new("a", 1).unwrap()],
            vec![Arc::new("b", 1).unwrap()]
        )
    );
}

#[test]
fn testConstructorWithInvalidData() {
    let error = Transition::from_values(
        "name",
        &Value::Array(php_array![true]),
        &Value::Array(php_array!["a"]),
    )
    .unwrap_err();
    assert!(error.is_a("TypeError"));
    assert_eq!(
        error.message(),
        "The type of arc is invalid. Expected string or Arc, got \"bool\"."
    );
}

#[test]
fn testLegacyGetter() {
    let transition = Transition::new("name", ["a"], ["b"]).unwrap();
    assert_eq!(
        (transition.get_froms(), transition.get_tos()),
        (vec!["a".to_owned()], vec!["b".to_owned()])
    );
}
