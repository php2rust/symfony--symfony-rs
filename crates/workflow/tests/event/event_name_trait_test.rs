//! Port of Tests/Event/EventNameTraitTest.php.
//!
//! Upstream: symfony/workflow Tests/Event/EventNameTraitTest.php

use php2rs_rustfony_workflow::event::{
    AnnounceEvent, CompletedEvent, EnterEvent, EnteredEvent, GuardEvent, LeaveEvent,
    TransitionEvent,
};
use rstest::rstest;

/// `$class::getName(...)`.
type GetName = fn(Option<&str>, Option<&str>) -> php2rs_rustfony_workflow::Result<String>;

/// `getEvents()`.
#[rstest]
#[case(AnnounceEvent::get_name, None, None, "workflow.announce")]
#[case(AnnounceEvent::get_name, Some("post"), None, "workflow.post.announce")]
#[case(
    AnnounceEvent::get_name,
    Some("post"),
    Some("publish"),
    "workflow.post.announce.publish"
)]
#[case(CompletedEvent::get_name, None, None, "workflow.completed")]
#[case(
    CompletedEvent::get_name,
    Some("post"),
    None,
    "workflow.post.completed"
)]
#[case(
    CompletedEvent::get_name,
    Some("post"),
    Some("publish"),
    "workflow.post.completed.publish"
)]
#[case(EnteredEvent::get_name, None, None, "workflow.entered")]
#[case(EnteredEvent::get_name, Some("post"), None, "workflow.post.entered")]
#[case(
    EnteredEvent::get_name,
    Some("post"),
    Some("published"),
    "workflow.post.entered.published"
)]
#[case(EnterEvent::get_name, None, None, "workflow.enter")]
#[case(EnterEvent::get_name, Some("post"), None, "workflow.post.enter")]
#[case(
    EnterEvent::get_name,
    Some("post"),
    Some("published"),
    "workflow.post.enter.published"
)]
#[case(GuardEvent::get_name, None, None, "workflow.guard")]
#[case(GuardEvent::get_name, Some("post"), None, "workflow.post.guard")]
#[case(
    GuardEvent::get_name,
    Some("post"),
    Some("publish"),
    "workflow.post.guard.publish"
)]
#[case(LeaveEvent::get_name, None, None, "workflow.leave")]
#[case(LeaveEvent::get_name, Some("post"), None, "workflow.post.leave")]
#[case(
    LeaveEvent::get_name,
    Some("post"),
    Some("published"),
    "workflow.post.leave.published"
)]
#[case(TransitionEvent::get_name, None, None, "workflow.transition")]
#[case(
    TransitionEvent::get_name,
    Some("post"),
    None,
    "workflow.post.transition"
)]
#[case(
    TransitionEvent::get_name,
    Some("post"),
    Some("publish"),
    "workflow.post.transition.publish"
)]
fn testEventNames(
    #[case] get_name: GetName,
    #[case] workflow_name: Option<&str>,
    #[case] transition_or_place_name: Option<&str>,
    #[case] expected: &str,
) {
    assert_eq!(
        get_name(workflow_name, transition_or_place_name).unwrap(),
        expected
    );
}

#[test]
fn testInvalidArgumentExceptionIsThrownIfWorkflowNameIsMissing() {
    let error = EnterEvent::get_name(None, Some("place")).unwrap_err();
    assert!(error.is_a("InvalidArgumentException"));
}
