//! Port of Symfony\Component\Mime\Test\Constraint\EmailHeaderSame.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Test/Constraint/EmailHeaderSame.php

use super::{Constraint, Error, headers};
use crate::header::Header;
use crate::message::AnyMessage;

/// `EmailHeaderSame`.
#[derive(Debug, Clone)]
pub struct EmailHeaderSame {
    header_name: String,
    expected_value: String,
}

impl EmailHeaderSame {
    /// `new EmailHeaderSame($headerName, $expectedValue)`.
    pub fn new(header_name: &str, expected_value: &str) -> Self {
        Self {
            header_name: header_name.to_owned(),
            expected_value: expected_value.to_owned(),
        }
    }

    /// `getHeaderValue()`: an `UnstructuredHeader`'s (or
    /// `ParameterizedHeader`'s) value, another header's body as a string.
    fn get_header_value(&self, message: &AnyMessage) -> Result<Option<Vec<u8>>, Error> {
        Ok(match headers(message)?.get(&self.header_name) {
            None => None,
            Some(Header::Unstructured(h)) => Some(h.get_value().to_vec()),
            Some(Header::Parameterized(h)) => Some(h.get_value().to_vec()),
            Some(header) => Some(header.get_body_as_string()?),
        })
    }
}

impl Constraint for EmailHeaderSame {
    fn to_string(&self) -> String {
        format!(
            "has header \"{}\" with value \"{}\"",
            self.header_name, self.expected_value
        )
    }

    fn matches(&self, message: &AnyMessage) -> Result<bool, Error> {
        if let AnyMessage::Raw(_) = message {
            return Err(Error::Logic(
                "Unable to test a message header on a RawMessage instance.".to_owned(),
            ));
        }

        Ok(self.get_header_value(message)?.as_deref() == Some(self.expected_value.as_bytes()))
    }

    fn failure_description(&self, message: &AnyMessage) -> Result<String, Error> {
        let value = self.get_header_value(message)?.map_or_else(
            || "null".to_owned(),
            |v| String::from_utf8_lossy(&v).into_owned(),
        );
        Ok(format!("the Email {} (value is {value})", self.to_string()))
    }
}
