//! Port of Tests/MarkingTest.php.
//!
//! Upstream: symfony/workflow Tests/MarkingTest.php

use php2rs_rustfony_workflow::Marking;

/// `assertPlaces()`: the places, sorted by name (`ksort`).
fn places(marking: &Marking) -> Vec<(String, i64)> {
    let mut places = marking.places().to_vec();
    places.sort();
    places
}

fn expected(places: &[(&str, i64)]) -> Vec<(String, i64)> {
    places.iter().map(|(p, n)| ((*p).to_owned(), *n)).collect()
}

#[test]
fn testMarking() {
    let mut marking = Marking::from_places([("a", 1)]).unwrap();
    let mut steps = vec![(marking.has("a"), marking.has("b"), places(&marking))];

    marking.mark("b");
    steps.push((marking.has("a"), marking.has("b"), places(&marking)));
    marking.unmark("a").unwrap();
    steps.push((marking.has("a"), marking.has("b"), places(&marking)));
    marking.unmark("b").unwrap();
    steps.push((marking.has("a"), marking.has("b"), places(&marking)));
    marking.mark("a");
    steps.push((marking.has("a"), marking.has("b"), places(&marking)));
    marking.mark("a");
    steps.push((marking.has("a"), marking.has("b"), places(&marking)));
    marking.unmark("a").unwrap();
    steps.push((marking.has("a"), marking.has("b"), places(&marking)));
    marking.unmark("a").unwrap();
    steps.push((marking.has("a"), marking.has("b"), places(&marking)));

    assert_eq!(
        steps,
        vec![
            (true, false, expected(&[("a", 1)])),
            (true, true, expected(&[("a", 1), ("b", 1)])),
            (false, true, expected(&[("b", 1)])),
            (false, false, expected(&[])),
            (true, false, expected(&[("a", 1)])),
            (true, false, expected(&[("a", 2)])),
            (true, false, expected(&[("a", 1)])),
            (false, false, expected(&[])),
        ]
    );
}

#[test]
fn testGuardNotMarked() {
    let mut marking = Marking::new();
    let error = marking.unmark("a").unwrap_err();
    assert_eq!(
        (error.is_a("LogicException"), error.message()),
        (true, "The place \"a\" is not marked.")
    );
}

#[test]
fn testUnmarkGuardResultTokenCountIsNotNegative() {
    let mut marking = Marking::from_places([("a", 1)]).unwrap();
    let error = marking.unmark_tokens("a", 2).unwrap_err();
    assert_eq!(
        (error.is_a("LogicException"), error.message()),
        (
            true,
            "The place \"a\" could not contain a negative token number: \"1\" (initial) - \"2\" (nbToken) = \"-1\"."
        )
    );
}

#[test]
fn testUnmarkGuardNbTokenIsGreaterThanZero() {
    let mut marking = Marking::from_places([("a", 1)]).unwrap();
    let error = marking.unmark_tokens("a", 0).unwrap_err();
    assert_eq!(
        (error.is_a("LogicException"), error.message()),
        (
            true,
            "The number of tokens must be greater than 0, \"0\" given."
        )
    );
}
