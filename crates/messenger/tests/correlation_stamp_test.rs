//! Upstream: symfony/messenger Tests/Stamp/CorrelationStampTest.php

use php2rs_compatibility_tools::value::PhpObject;
use php2rs_rustfony_messenger::stamp::{CorrelationStamp, PROPAGATED_STAMP_INTERFACE};

use crate::support::assert_unserializable;

#[test]
fn testTheGivenIdIsKept() {
    assert_eq!(
        "the-request-id",
        CorrelationStamp::new("the-request-id").get_id()
    );
}

#[test]
fn testItIsPropagated() {
    assert!(CorrelationStamp::new("the-request-id").instance_of(PROPAGATED_STAMP_INTERFACE));
}

#[test]
fn testItIsSerializable() {
    assert_unserializable(CorrelationStamp::new("the-request-id"));
}
