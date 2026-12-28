//! Port of Tests/StateMachineTest.php.
//!
//! Upstream: symfony/workflow Tests/StateMachineTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_workflow::event::GuardEvent;
use php2rs_rustfony_workflow::{TransitionBlocker, Workflow, WorkflowInterface};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};

use crate::fixtures::Subject;
use crate::workflow_builder::create_complex_state_machine_definition;

/// `new StateMachine($definition, null, $dispatcher)`.
fn state_machine(dispatcher: Option<Arc<EventDispatcher>>) -> Arc<Workflow> {
    Workflow::state_machine(
        Arc::new(create_complex_state_machine_definition()),
        None,
        dispatcher.map(|d| d as _),
        Workflow::UNNAMED,
        None,
    )
    .unwrap()
}

/// `$subject->setMarking($place)`.
fn set_marking(subject: &Subject, place: &str) {
    subject.0.set("marking", Value::string(place));
}

fn can(net: &Workflow, subject: &Subject, transition: &str) -> bool {
    net.can(&subject.object(), transition).unwrap()
}

fn unblocked(net: &Workflow, subject: &Subject, transition: &str) -> bool {
    net.build_transition_blocker_list(&subject.object(), transition)
        .unwrap()
        .is_empty()
}

/// The guard listener that blocks with `Transition blocker of place
/// <the transition's first from place>`.
fn dispatcher_with_place_blocker() -> Arc<EventDispatcher> {
    let dispatcher = Arc::new(EventDispatcher::new());
    let listener = Listener::closure(|event, _, _| {
        let event = event.downcast_mut::<GuardEvent>().unwrap();
        let message = format!(
            "Transition blocker of place {}",
            event.transition().froms()[0].place
        );
        event.add_transition_blocker(TransitionBlocker::new(message, "blocker"));
        Ok(())
    });
    dispatcher
        .add_listener("workflow.guard", listener, 0)
        .unwrap();
    dispatcher
}

#[test]
fn testCan() {
    let net = state_machine(None);
    let subject = Subject::new();
    // If you are in place "a" you should be able to apply "t1".
    set_marking(&subject, "a");
    let in_a = can(&net, &subject, "t1");
    set_marking(&subject, "d");
    let in_d = can(&net, &subject, "t1");
    set_marking(&subject, "b");
    let in_b = can(&net, &subject, "t1");
    assert_eq!((in_a, in_d, in_b), (true, true, false));
}

#[test]
fn testCanWithMultipleTransition() {
    let net = state_machine(None);
    let subject = Subject::new();
    // If you are in place "b" you should be able to apply "t1" and "t2".
    set_marking(&subject, "b");
    assert_eq!(
        (can(&net, &subject, "t2"), can(&net, &subject, "t3")),
        (true, true)
    );
}

#[test]
fn testBuildTransitionBlockerList() {
    let net = state_machine(None);
    let subject = Subject::new();
    set_marking(&subject, "a");
    let in_a = unblocked(&net, &subject, "t1");
    set_marking(&subject, "d");
    let in_d = unblocked(&net, &subject, "t1");
    set_marking(&subject, "b");
    let in_b = unblocked(&net, &subject, "t1");
    assert_eq!((in_a, in_d, in_b), (true, true, false));
}

#[test]
fn testBuildTransitionBlockerListWithMultipleTransitions() {
    let net = state_machine(None);
    let subject = Subject::new();
    set_marking(&subject, "b");
    assert_eq!(
        (
            unblocked(&net, &subject, "t2"),
            unblocked(&net, &subject, "t3")
        ),
        (true, true)
    );
}

#[test]
fn testBuildTransitionBlockerListReturnsExpectedReasonOnBranchMerge() {
    let net = state_machine(Some(dispatcher_with_place_blocker()));
    let subject = Subject::new();

    // There may be multiple transitions with the same name. Make sure that
    // transitions that are enabled by the marking are evaluated.
    // see https://github.com/symfony/symfony/issues/28432
    let mut seen = Vec::new();
    for place in ["a", "d"] {
        set_marking(&subject, place);
        let list = net
            .build_transition_blocker_list(&subject.object(), "t1")
            .unwrap();
        let first = list.iter().next().unwrap();
        seen.push((
            list.count(),
            first.get_message().to_owned(),
            first.get_code().to_owned(),
        ));
    }
    assert_eq!(
        seen,
        vec![
            (
                1,
                "Transition blocker of place a".to_owned(),
                "blocker".to_owned()
            ),
            (
                1,
                "Transition blocker of place d".to_owned(),
                "blocker".to_owned()
            ),
        ]
    );
}

#[test]
fn testApplyReturnsExpectedReasonOnBranchMerge() {
    let net = state_machine(Some(dispatcher_with_place_blocker()));
    let subject = Subject::new();

    // There may be multiple transitions with the same name. Make sure that
    // all transitions that are enabled by the marking are evaluated.
    // see https://github.com/symfony/symfony/issues/34489
    let error = net
        .apply(&subject.object(), "t1", PhpArray::new())
        .err()
        .unwrap();
    assert!(error.is_a("Symfony\\Component\\Workflow\\Exception\\NotEnabledTransitionException"));
    let first = error
        .get_transition_blocker_list()
        .unwrap()
        .iter()
        .next()
        .unwrap()
        .clone();
    assert_eq!(
        (first.get_message(), first.get_code()),
        ("Transition blocker of place a", "blocker")
    );
}
