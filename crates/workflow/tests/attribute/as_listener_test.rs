//! Port of Tests/Attribute/AsListenerTest.php.
//!
//! Upstream: symfony/workflow Tests/Attribute/AsListenerTest.php

use rstest::rstest;
use symfony_workflow::attribute::{AsListener, Kind};

/// `new $class($workflow, $node)`.
fn attribute(
    kind: Kind,
    workflow: Option<&str>,
    node: Option<&str>,
) -> symfony_workflow::Result<AsListener> {
    AsListener::new(kind, workflow, node, None, 0, None)
}

/// `provideOkTests()`.
#[rstest]
#[case(Kind::Announce, "workflow.announce", None, None)]
#[case(Kind::Announce, "workflow.w.announce", Some("w"), None)]
#[case(Kind::Announce, "workflow.w.announce.n", Some("w"), Some("n"))]
#[case(Kind::Completed, "workflow.completed", None, None)]
#[case(Kind::Completed, "workflow.w.completed", Some("w"), None)]
#[case(Kind::Completed, "workflow.w.completed.n", Some("w"), Some("n"))]
#[case(Kind::Enter, "workflow.enter", None, None)]
#[case(Kind::Enter, "workflow.w.enter", Some("w"), None)]
#[case(Kind::Enter, "workflow.w.enter.n", Some("w"), Some("n"))]
#[case(Kind::Entered, "workflow.entered", None, None)]
#[case(Kind::Entered, "workflow.w.entered", Some("w"), None)]
#[case(Kind::Entered, "workflow.w.entered.n", Some("w"), Some("n"))]
#[case(Kind::Guard, "workflow.guard", None, None)]
#[case(Kind::Guard, "workflow.w.guard", Some("w"), None)]
#[case(Kind::Guard, "workflow.w.guard.n", Some("w"), Some("n"))]
#[case(Kind::Leave, "workflow.leave", None, None)]
#[case(Kind::Leave, "workflow.w.leave", Some("w"), None)]
#[case(Kind::Leave, "workflow.w.leave.n", Some("w"), Some("n"))]
#[case(Kind::Transition, "workflow.transition", None, None)]
#[case(Kind::Transition, "workflow.w.transition", Some("w"), None)]
#[case(Kind::Transition, "workflow.w.transition.n", Some("w"), Some("n"))]
fn testOk(
    #[case] kind: Kind,
    #[case] expected_event: &str,
    #[case] workflow: Option<&str>,
    #[case] node: Option<&str>,
) {
    assert_eq!(
        attribute(kind, workflow, node).unwrap().event,
        expected_event
    );
}

/// The `LogicException` of `new $class(<argument>: 'some')`.
fn error_of(kind: Kind) -> (String, String) {
    let error = attribute(kind, None, Some("some")).err().unwrap();
    (error.class_name().to_owned(), error.message().to_owned())
}

fn expected(argument: &str, kind: Kind) -> (String, String) {
    (
        "Symfony\\Component\\Workflow\\Exception\\LogicException".to_owned(),
        format!(
            "The \"{argument}\" argument of \"{}\" cannot be used without a \"workflow\" argument.",
            kind.class()
        ),
    )
}

/// `provideTransitionThrowException()`.
#[rstest]
#[case(Kind::Announce)]
#[case(Kind::Completed)]
#[case(Kind::Guard)]
#[case(Kind::Transition)]
fn testTransitionThrowException(#[case] kind: Kind) {
    assert_eq!(error_of(kind), expected("transition", kind));
}

/// `providePlaceThrowException()`.
#[rstest]
#[case(Kind::Entered)]
#[case(Kind::Enter)]
#[case(Kind::Leave)]
fn testPlaceThrowException(#[case] kind: Kind) {
    assert_eq!(error_of(kind), expected("place", kind));
}
