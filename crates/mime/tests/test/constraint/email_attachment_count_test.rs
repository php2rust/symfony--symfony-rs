//! EmailAttachmentCountTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Test/Constraint/EmailAttachmentCountTest.php

use php2rs_rustfony_mime::Email;
use php2rs_rustfony_mime::test::constraint::{Constraint, EmailAttachmentCount};

use super::failure;

#[test]
fn testToString() {
    let constraint = EmailAttachmentCount::new(1);

    assert_eq!("has sent \"1\" attachment(s)", constraint.to_string());
}

#[test]
fn testFailureDescription() {
    let mut email = Email::default();
    email
        .attach("attachment content", Some(b"attachment.txt"), None)
        .unwrap();

    assert_eq!(
        "Failed asserting that the Email has sent \"2\" attachment(s).",
        failure(&EmailAttachmentCount::new(2), email)
    );
}
