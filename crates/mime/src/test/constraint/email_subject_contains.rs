//! Port of Symfony\Component\Mime\Test\Constraint\EmailSubjectContains.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Test/Constraint/EmailSubjectContains.php

use std::fmt::Write as _;

use super::{Constraint, Error};
use crate::message::AnyMessage;

/// `EmailSubjectContains`.
#[derive(Debug, Clone)]
pub struct EmailSubjectContains {
    expected_subject_value: String,
}

impl EmailSubjectContains {
    /// `new EmailSubjectContains($expectedSubjectValue)`.
    pub fn new(expected_subject_value: &str) -> Self {
        Self {
            expected_subject_value: expected_subject_value.to_owned(),
        }
    }
}

impl Constraint for EmailSubjectContains {
    fn to_string(&self) -> String {
        format!(
            "contains subject with value \"{}\"",
            self.expected_subject_value
        )
    }

    fn matches(&self, other: &AnyMessage) -> Result<bool, Error> {
        let AnyMessage::Email(email) = other else {
            return Err(Error::Logic(
                "Can only test a message subject on an Email instance.".to_owned(),
            ));
        };

        let subject = email.get_subject().unwrap_or_default();
        let expected = self.expected_subject_value.as_bytes();
        Ok(expected.is_empty() || subject.windows(expected.len()).any(|w| w == expected))
    }

    fn failure_description(&self, other: &AnyMessage) -> Result<String, Error> {
        let mut message = format!("The email subject {}", self.to_string());
        if let AnyMessage::Email(email) = other {
            let subject = email.get_subject().map_or_else(
                || "<empty>".to_owned(),
                |s| String::from_utf8_lossy(&s).into_owned(),
            );
            let _ = write!(message, ". The subject was: \"{subject}\"");
        }

        Ok(message)
    }
}
