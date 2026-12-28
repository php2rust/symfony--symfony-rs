//! Port of Tests/Attribute/AsListenerTest.php.
//!
//! Upstream: symfony/workflow Tests/Attribute/AsListenerTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_workflow::attribute::{AsListener, AsWorkflow, Kind};
use rstest::rstest;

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
    assert_eq!(AsListener::new(kind, workflow, node).event, expected_event);
}

#[test]
fn testBeforeAndAfterReachTheParentAttribute() {
    let attribute = AsListener {
        before: Value::from("app.first"),
        after: Value::Array(php_array!["stdClass"]),
        ..AsListener::new(Kind::Enter, Some("w"), Some("n"))
    };

    assert_eq!("workflow.w.enter.n", attribute.event);
    assert_eq!(None, attribute.priority);
    assert_eq!(Value::from("app.first"), attribute.before);
    assert_eq!(Value::Array(php_array!["stdClass"]), attribute.after);
}

/// The event of `new $class(<transition or place>: 'some')`.
fn assert_placeholder(kind: Kind, keyword: &str) {
    assert_eq!(
        format!("workflow.{}.{keyword}.some", AsWorkflow::NAME_PLACEHOLDER),
        AsListener::new(kind, None, Some("some")).event
    );
}

/// `provideTransitionWithoutWorkflow()`.
#[rstest]
#[case(Kind::Announce, "announce")]
#[case(Kind::Completed, "completed")]
#[case(Kind::Guard, "guard")]
#[case(Kind::Transition, "transition")]
fn testTransitionWithoutWorkflowUsesAPlaceholder(#[case] kind: Kind, #[case] keyword: &str) {
    assert_placeholder(kind, keyword);
}

/// `providePlaceWithoutWorkflow()`.
#[rstest]
#[case(Kind::Entered, "entered")]
#[case(Kind::Enter, "enter")]
#[case(Kind::Leave, "leave")]
fn testPlaceWithoutWorkflowUsesAPlaceholder(#[case] kind: Kind, #[case] keyword: &str) {
    assert_placeholder(kind, keyword);
}
