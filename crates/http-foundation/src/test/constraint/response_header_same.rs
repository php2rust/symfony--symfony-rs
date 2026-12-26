//! Port of Symfony\Component\HttpFoundation\Test\Constraint\ResponseHeaderSame.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/ResponseHeaderSame.php

use super::Constraint;
use crate::response::Response;

/// `ResponseHeaderSame`.
#[derive(Debug, Clone)]
pub struct ResponseHeaderSame {
    header_name: String,
    expected_value: String,
}

impl ResponseHeaderSame {
    /// `new ResponseHeaderSame($headerName, $expectedValue)`.
    #[must_use]
    pub fn new(header_name: &str, expected_value: &str) -> Self {
        Self {
            header_name: header_name.to_owned(),
            expected_value: expected_value.to_owned(),
        }
    }
}

impl Constraint<Response> for ResponseHeaderSame {
    fn to_string(&self) -> String {
        format!(
            "has header \"{}\" with value \"{}\"",
            self.header_name, self.expected_value
        )
    }

    fn matches(&self, response: &Response) -> crate::exception::Result<bool> {
        Ok(response
            .headers()
            .get(&self.header_name, None)
            .is_some_and(|value| value.as_bytes() == self.expected_value.as_bytes()))
    }

    fn failure_description(&self, response: &Response) -> String {
        let description = format!("the Response {}", self.to_string());
        match response.headers().get(&self.header_name, None) {
            None => format!("{description}, header \"{}\" is not set", self.header_name),
            // nothing to add when both values match, which is the case when the assertion is negated
            Some(actual) if actual.as_bytes() == self.expected_value.as_bytes() => description,
            Some(actual) => format!(
                "{description}, value of header \"{}\" is \"{}\"",
                self.header_name,
                actual.to_string_lossy()
            ),
        }
    }
}
