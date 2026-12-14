//! Port of Symfony\Component\Mime\Test\Constraint\EmailTextBodyContains.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Test/Constraint/EmailTextBodyContains.php

use super::{Constraint, Error, body_contains};
use crate::message::AnyMessage;

/// `EmailTextBodyContains`.
#[derive(Debug, Clone)]
pub struct EmailTextBodyContains {
    expected_text: String,
}

impl EmailTextBodyContains {
    /// `new EmailTextBodyContains($expectedText)`.
    pub fn new(expected_text: &str) -> Self {
        Self {
            expected_text: expected_text.to_owned(),
        }
    }
}

impl Constraint for EmailTextBodyContains {
    fn to_string(&self) -> String {
        format!("contains \"{}\"", self.expected_text)
    }

    fn matches(&self, message: &AnyMessage) -> Result<bool, Error> {
        let AnyMessage::Email(email) = message else {
            return Err(Error::Logic(
                "Unable to test a message text body on a RawMessage or Message instance."
                    .to_owned(),
            ));
        };

        body_contains(email.get_text_body(), &self.expected_text)
    }

    fn failure_description(&self, _message: &AnyMessage) -> Result<String, Error> {
        Ok(format!("the Email text body {}", self.to_string()))
    }
}
