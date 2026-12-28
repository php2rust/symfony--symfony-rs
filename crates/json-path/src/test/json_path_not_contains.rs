//! `Test\\JsonPathNotContains`.
//!
//! Upstream: symfony/json-path Test/JsonPathNotContains.php

use php2rs_compatibility_tools::value::Value;

use super::{Constraint, find};
use crate::json_path::JsonPath;

/// `JsonPathNotContains`.
#[derive(Debug, Clone)]
pub struct JsonPathNotContains {
    json_path: JsonPath,
    json: String,
    strict: bool,
}

impl JsonPathNotContains {
    /// `new JsonPathNotContains($jsonPath, $json, $strict)`.
    pub fn new(json_path: impl Into<JsonPath>, json: impl Into<String>, strict: bool) -> Self {
        Self {
            json_path: json_path.into(),
            json: json.into(),
            strict,
        }
    }
}

impl Constraint for JsonPathNotContains {
    fn to_string(&self) -> String {
        format!(
            "is not found in elements at JSON path \"{}\"",
            self.json_path
        )
    }

    fn matches(&self, other: &Value) -> bool {
        find(&self.json_path, &self.json).is_some_and(|result| {
            !result.iter().any(|value| {
                if self.strict {
                    value == other
                } else {
                    php2rs_compatibility_tools::value::compare::loose_equals(value, other)
                }
            })
        })
    }
}
