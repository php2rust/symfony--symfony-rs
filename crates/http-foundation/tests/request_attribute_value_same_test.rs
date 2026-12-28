//! Port of RequestAttributeValueSameTest.php at symfony/http-foundation. Names and assertions
//! are PHPUnit's.
//!
//! Upstream: symfony/http-foundation Tests/Test/Constraint/RequestAttributeValueSameTest.php
#![allow(clippy::unwrap_used, reason = "test code; a panic is a test failure")]

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_http_foundation::request::Request;
use php2rs_rustfony_http_foundation::test::constraint::{
    Constraint, Error, RequestAttributeValueSame,
};

#[test]
fn testConstraint() {
    let mut request = Request::default();
    request.attributes_mut().set("foo", Value::string("bar"));
    let constraint = RequestAttributeValueSame::new("foo", "bar");
    assert!(constraint.evaluate(&request, "", true).unwrap());
    let constraint = RequestAttributeValueSame::new("bar", "foo");
    assert!(!constraint.evaluate(&request, "", true).unwrap());

    let Err(Error::ExpectationFailed(message)) = constraint.evaluate(&request, "", false) else {
        panic!("ExpectationFailedException expected");
    };
    assert!(
        message.contains(
            "Failed asserting that the Request has attribute \"bar\" with value \"foo\"."
        )
    );
}
