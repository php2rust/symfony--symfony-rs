//! Port of Symfony\Component\Mime\Test\Constraint\EmailAddressContains.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Test/Constraint/EmailAddressContains.php

use super::{Constraint, Error, headers};
use crate::header::Header;
use crate::message::AnyMessage;

/// `EmailAddressContains`.
#[derive(Debug, Clone)]
pub struct EmailAddressContains {
    header_name: String,
    expected_value: String,
}

impl EmailAddressContains {
    /// `new EmailAddressContains($headerName, $expectedValue)`.
    pub fn new(header_name: &str, expected_value: &str) -> Self {
        Self {
            header_name: header_name.to_owned(),
            expected_value: expected_value.to_owned(),
        }
    }
}

impl Constraint for EmailAddressContains {
    fn to_string(&self) -> String {
        format!(
            "contains address \"{}\" with value \"{}\"",
            self.header_name, self.expected_value
        )
    }

    fn matches(&self, message: &AnyMessage) -> Result<bool, Error> {
        if let AnyMessage::Raw(_) = message {
            return Err(Error::Logic(
                "Unable to test a message address on a RawMessage instance.".to_owned(),
            ));
        }

        let expected = self.expected_value.as_bytes();
        match headers(message)?.get(&self.header_name) {
            Some(Header::Mailbox(header)) => Ok(header.get_address().get_address() == expected),
            Some(Header::MailboxList(header)) => Ok(header
                .get_addresses()
                .iter()
                .any(|address| address.get_address() == expected)),
            _ => Err(Error::Logic(
                "Unable to test a message address on a non-address header.".to_owned(),
            )),
        }
    }

    fn failure_description(&self, message: &AnyMessage) -> Result<String, Error> {
        let Some(header) = headers(message)?.get(&self.header_name) else {
            return Err(Error::Type(
                "Call to a member function getBodyAsString() on null".to_owned(),
            ));
        };
        Ok(format!(
            "the Email {} (value is {})",
            self.to_string(),
            String::from_utf8_lossy(&header.get_body_as_string()?)
        ))
    }
}
