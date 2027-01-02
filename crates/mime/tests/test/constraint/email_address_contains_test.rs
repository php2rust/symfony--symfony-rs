//! EmailAddressContainsTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Test/Constraint/EmailAddressContainsTest.php

use php2rs_rustfony_mime::header::Headers;
use php2rs_rustfony_mime::test::constraint::{Constraint, EmailAddressContains, Error};
use php2rs_rustfony_mime::{AnyMessage, Email};

use super::failure;

#[test]
fn testToString() {
    let constraint = EmailAddressContains::new("headerName", "expectedValue");

    assert_eq!(
        "contains address \"headerName\" with value \"expectedValue\"",
        constraint.to_string()
    );
}

#[test]
fn testFailureDescription() {
    let mailbox_header = "text@example.com";
    let mut headers = Headers::default();
    headers
        .add_mailbox_header(mailbox_header, "actualValue@example.com")
        .unwrap();

    assert_eq!(
        "Failed asserting that the Email contains address \"text@example.com\" with value \"expectedValue@example.com\" (value is actualValue@example.com).",
        failure(
            &EmailAddressContains::new(mailbox_header, "expectedValue@example.com"),
            Email::new(Some(headers), None)
        )
    );
}

#[test]
fn testAbsentHeaderDoesNotContainTheAddress() {
    let constraint = EmailAddressContains::new("Bcc", "foo@example.com");

    // LogicalNot is the negation of this result
    assert!(
        !constraint
            .matches(&AnyMessage::from(Email::default()))
            .unwrap()
    );
}

#[test]
fn testFailureDescriptionWithAbsentHeader() {
    assert_eq!(
        "Failed asserting that the Email contains address \"Bcc\" with value \"foo@example.com\" (value is null).",
        failure(
            &EmailAddressContains::new("Bcc", "foo@example.com"),
            Email::default()
        )
    );
}

#[test]
fn testNonAddressHeader() {
    let mut email = Email::default();
    email.subject("foo").unwrap();

    let error = EmailAddressContains::new("Subject", "foo@example.com")
        .evaluate(&AnyMessage::from(email), "", false)
        .unwrap_err();
    let Error::Logic(message) = error else {
        panic!("a LogicException");
    };
    assert_eq!(
        "Unable to test a message address on a non-address header.",
        message
    );
}
