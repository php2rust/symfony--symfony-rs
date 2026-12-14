//! Port of Symfony\Component\Mime\Test\Constraint\EmailAttachmentCount.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Test/Constraint/EmailAttachmentCount.php

use super::{Constraint, Error};
use crate::message::AnyMessage;

/// `EmailAttachmentCount`.
#[derive(Debug, Clone)]
pub struct EmailAttachmentCount {
    expected_value: i64,
}

impl EmailAttachmentCount {
    /// `new EmailAttachmentCount($expectedValue)`.
    pub fn new(expected_value: i64) -> Self {
        Self { expected_value }
    }
}

impl Constraint for EmailAttachmentCount {
    fn to_string(&self) -> String {
        format!("has sent \"{}\" attachment(s)", self.expected_value)
    }

    fn matches(&self, message: &AnyMessage) -> Result<bool, Error> {
        let AnyMessage::Email(email) = message else {
            return Err(Error::Logic(
                "Unable to test a message attachment on a RawMessage or Message instance."
                    .to_owned(),
            ));
        };

        Ok(i64::try_from(email.get_attachments().len()).ok() == Some(self.expected_value))
    }

    fn failure_description(&self, _message: &AnyMessage) -> Result<String, Error> {
        Ok(format!("the Email {}", self.to_string()))
    }
}
