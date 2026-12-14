//! Port of Symfony\Component\Mime\Test\Constraint\EmailHasHeader.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Test/Constraint/EmailHasHeader.php

use super::{Constraint, Error, headers};
use crate::message::AnyMessage;

/// `EmailHasHeader`.
#[derive(Debug, Clone)]
pub struct EmailHasHeader {
    header_name: String,
}

impl EmailHasHeader {
    /// `new EmailHasHeader($headerName)`.
    pub fn new(header_name: &str) -> Self {
        Self {
            header_name: header_name.to_owned(),
        }
    }
}

impl Constraint for EmailHasHeader {
    fn to_string(&self) -> String {
        format!("has header \"{}\"", self.header_name)
    }

    fn matches(&self, message: &AnyMessage) -> Result<bool, Error> {
        if let AnyMessage::Raw(_) = message {
            return Err(Error::Logic(
                "Unable to test a message header on a RawMessage instance.".to_owned(),
            ));
        }

        Ok(headers(message)?.has(&self.header_name))
    }

    fn failure_description(&self, _message: &AnyMessage) -> Result<String, Error> {
        Ok(format!("the Email {}", self.to_string()))
    }
}
