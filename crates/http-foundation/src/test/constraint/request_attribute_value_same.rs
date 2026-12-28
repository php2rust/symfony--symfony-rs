//! Port of Symfony\Component\HttpFoundation\Test\Constraint\RequestAttributeValueSame.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/RequestAttributeValueSame.php

use php2rs_compatibility_tools::value::Value;

use super::Constraint;
use crate::request::Request;

/// `RequestAttributeValueSame`.
#[derive(Debug, Clone)]
pub struct RequestAttributeValueSame {
    name: String,
    value: String,
}

impl RequestAttributeValueSame {
    /// `new RequestAttributeValueSame($name, $value)`.
    #[must_use]
    pub fn new(name: &str, value: &str) -> Self {
        Self {
            name: name.to_owned(),
            value: value.to_owned(),
        }
    }
}

impl Constraint<Request> for RequestAttributeValueSame {
    fn to_string(&self) -> String {
        format!(
            "has attribute \"{}\" with value \"{}\"",
            self.name, self.value
        )
    }

    fn matches(&self, request: &Request) -> crate::exception::Result<bool> {
        Ok(Value::string(self.value.as_str())
            .identical(&request.attributes().get(&self.name, Value::Null)))
    }

    fn failure_description(&self, _request: &Request) -> String {
        format!("the Request {}", self.to_string())
    }
}
