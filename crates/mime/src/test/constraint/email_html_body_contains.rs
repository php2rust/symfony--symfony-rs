//! Port of Symfony\Component\Mime\Test\Constraint\EmailHtmlBodyContains.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Test/Constraint/EmailHtmlBodyContains.php

use super::{Constraint, Error, body_contains};
use crate::message::AnyMessage;

/// `EmailHtmlBodyContains`.
#[derive(Debug, Clone)]
pub struct EmailHtmlBodyContains {
    expected_text: String,
}

impl EmailHtmlBodyContains {
    /// `new EmailHtmlBodyContains($expectedText)`.
    pub fn new(expected_text: &str) -> Self {
        Self {
            expected_text: expected_text.to_owned(),
        }
    }
}

impl Constraint for EmailHtmlBodyContains {
    fn to_string(&self) -> String {
        format!("contains \"{}\"", self.expected_text)
    }

    fn matches(&self, message: &AnyMessage) -> Result<bool, Error> {
        let AnyMessage::Email(email) = message else {
            return Err(Error::Logic(
                "Unable to test a message HTML body on a RawMessage or Message instance."
                    .to_owned(),
            ));
        };

        body_contains(email.get_html_body(), &self.expected_text)
    }

    fn failure_description(&self, _message: &AnyMessage) -> Result<String, Error> {
        Ok(format!("the Email HTML body {}", self.to_string()))
    }
}
