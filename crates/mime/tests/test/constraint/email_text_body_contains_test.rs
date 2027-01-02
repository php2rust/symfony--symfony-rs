//! EmailTextBodyContainsTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Test/Constraint/EmailTextBodyContainsTest.php

use php2rs_rustfony_mime::Email;
use php2rs_rustfony_mime::test::constraint::{Constraint, EmailTextBodyContains};

use super::failure;

#[test]
fn testToString() {
    let constraint = EmailTextBodyContains::new("expectedValue");

    assert_eq!("contains \"expectedValue\"", constraint.to_string());
}

#[test]
fn testFailureDescription() {
    let expected_value = "expectedValue";
    let mut email = Email::default();
    email
        .html(Some(expected_value.into()), "utf-8")
        .unwrap()
        .text(Some("actualValue".into()), "utf-8")
        .unwrap();

    assert_eq!(
        "Failed asserting that the Email text body contains \"expectedValue\".",
        failure(&EmailTextBodyContains::new(expected_value), email)
    );
}
