//! The tests of the `Test\Constraint` namespace (Tests/Test/Constraint).
//!
//! Upstream: none

mod email_address_contains_test;
mod email_attachment_count_test;
mod email_has_header_test;
mod email_html_body_contains_test;
mod email_text_body_contains_test;

use php2rs_rustfony_mime::test::constraint::{Constraint, Error};
use php2rs_rustfony_mime::{AnyMessage, Email};

/// `$constraint->evaluate($email)`: the `ExpectationFailedException`
/// message.
pub fn failure(constraint: &dyn Constraint, email: Email) -> String {
    match constraint.evaluate(&AnyMessage::from(email), "", false) {
        Err(Error::ExpectationFailed(message)) => message,
        other => panic!("expected an ExpectationFailedException, got {other:?}"),
    }
}
