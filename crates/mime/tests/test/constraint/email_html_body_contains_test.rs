//! EmailHtmlBodyContainsTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Test/Constraint/EmailHtmlBodyContainsTest.php

use php2rs_rustfony_mime::Email;
use php2rs_rustfony_mime::test::constraint::{Constraint, EmailHtmlBodyContains};

use super::failure;

#[test]
fn testToString() {
    let constraint = EmailHtmlBodyContains::new("expectedValue");

    assert_eq!("contains \"expectedValue\"", constraint.to_string());
}

#[test]
fn testFailureDescription() {
    let expected_value = "expectedValue";
    let mut email = Email::default();
    email
        .html(Some("actualValue".into()), "utf-8")
        .unwrap()
        .text(Some(expected_value.into()), "utf-8")
        .unwrap();

    assert_eq!(
        "Failed asserting that the Email HTML body contains \"expectedValue\".",
        failure(&EmailHtmlBodyContains::new(expected_value), email)
    );
}
