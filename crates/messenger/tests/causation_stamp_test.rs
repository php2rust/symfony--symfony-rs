//! Upstream: symfony/messenger Tests/Stamp/CausationStampTest.php

use php2rs_compatibility_tools::value::PhpObject;
use php2rs_rustfony_messenger::stamp::{
    CausationStamp, NON_SENDABLE_STAMP_INTERFACE, PROPAGATED_STAMP_INTERFACE,
};

use crate::support::assert_unserializable;

#[test]
fn testItHoldsTheIdOfTheCausingMessage() {
    assert_eq!(
        "the-message-id",
        CausationStamp::new("the-message-id").get_id()
    );
}

#[test]
fn testItIsSentButNotPropagated() {
    let stamp = CausationStamp::new("the-message-id");

    assert!(!stamp.instance_of(PROPAGATED_STAMP_INTERFACE));
    assert!(!stamp.instance_of(NON_SENDABLE_STAMP_INTERFACE));
}

#[test]
fn testItIsSerializable() {
    assert_unserializable(CausationStamp::new("the-message-id"));
}
