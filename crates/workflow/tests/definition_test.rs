//! Port of Tests/DefinitionTest.php.
//!
//! Upstream: symfony/workflow Tests/DefinitionTest.php

use std::sync::Arc;

use php2rs_rustfony_workflow::{Definition, InitialPlaces};

use crate::workflow_builder::{range, transition};

#[test]
fn testAddPlaces() {
    let places = range('a', 'e');
    let definition = Definition::new(&places, [], InitialPlaces::None, None).unwrap();
    assert_eq!(definition.get_places().len(), 5);
    assert_eq!(definition.get_initial_places(), ["a"]);
}

#[test]
fn testSetInitialPlace() {
    let places = range('a', 'e');
    let definition = Definition::new(&places, [], places[3].as_str(), None).unwrap();
    assert_eq!(definition.get_initial_places(), [places[3].clone()]);
}

#[test]
fn testSetInitialPlaces() {
    let places = range('a', 'e');
    let definition = Definition::new(&places, [], vec!["a", "e"], None).unwrap();
    assert_eq!(definition.get_initial_places(), ["a", "e"]);
}

#[test]
fn testSetInitialPlaceAndPlaceIsNotDefined() {
    let error = Definition::new(Vec::<String>::new(), [], "d", None).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Workflow\\Exception\\LogicException"));
    assert_eq!(
        error.message(),
        "Place \"d\" cannot be the initial place as it does not exist."
    );
}

#[test]
fn testAddTransition() {
    let places = range('a', 'b');
    let t = transition("name", [places[0].as_str()], [places[1].as_str()]);
    let definition = Definition::new(&places, [t.clone()], InitialPlaces::None, None).unwrap();
    assert_eq!(definition.get_transitions().len(), 1);
    assert!(Arc::ptr_eq(&t, &definition.get_transitions()[0]));
}

#[test]
fn testAddTransitionAndFromPlaceIsNotDefined() {
    let places = range('a', 'b');
    let definition = Definition::new(
        &places,
        [transition("name", ["c"], [places[1].as_str()])],
        InitialPlaces::None,
        None,
    )
    .unwrap();
    assert!(definition.places().contains(&"c".to_owned()));
}

#[test]
fn testAddTransitionAndToPlaceIsNotDefined() {
    let places = range('a', 'b');
    let definition = Definition::new(
        &places,
        [transition("name", [places[0].as_str()], ["c"])],
        InitialPlaces::None,
        None,
    )
    .unwrap();
    assert!(definition.places().contains(&"c".to_owned()));
}
