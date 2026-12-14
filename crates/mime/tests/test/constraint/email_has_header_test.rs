//! EmailHasHeaderTest.php at symfony/mime v8.1.10.
//!
//! Upstream: symfony/mime Tests/Test/Constraint/EmailHasHeaderTest.php

use symfony_mime::Email;
use symfony_mime::header::Headers;
use symfony_mime::test::constraint::{Constraint, EmailHasHeader};

use super::failure;

#[test]
fn testToString() {
    let constraint = EmailHasHeader::new("headerName");

    assert_eq!("has header \"headerName\"", constraint.to_string());
}

#[test]
fn testFailureDescription() {
    let mut headers = Headers::default();
    headers
        .add_mailbox_header("headerName", "test@example.com")
        .unwrap();

    assert_eq!(
        "Failed asserting that the Email has header \"not existing header\".",
        failure(
            &EmailHasHeader::new("not existing header"),
            Email::new(Some(headers), None)
        )
    );
}
