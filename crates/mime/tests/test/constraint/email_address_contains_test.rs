//! EmailAddressContainsTest.php at symfony/mime v8.2.2.
//!
//! Upstream: symfony/mime Tests/Test/Constraint/EmailAddressContainsTest.php

use php2rs_rustfony_mime::Email;
use php2rs_rustfony_mime::header::Headers;
use php2rs_rustfony_mime::test::constraint::{Constraint, EmailAddressContains};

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
