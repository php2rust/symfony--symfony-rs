//! `Test\\JsonPathNotEquals`.
//!
//! Upstream: symfony/json-path Test/JsonPathNotEquals.php

use php2rs_compatibility_tools::value::Value;

use super::{Constraint, find, list};
use crate::json_path::JsonPath;

/// `JsonPathNotEquals`.
#[derive(Debug, Clone)]
pub struct JsonPathNotEquals {
    json_path: JsonPath,
    json: String,
}

impl JsonPathNotEquals {
    /// `new JsonPathNotEquals($jsonPath, $json)`.
    pub fn new(json_path: impl Into<JsonPath>, json: impl Into<String>) -> Self {
        Self {
            json_path: json_path.into(),
            json: json.into(),
        }
    }
}

impl Constraint for JsonPathNotEquals {
    fn to_string(&self) -> String {
        format!("does not equal JSON path \"{}\" result", self.json_path)
    }

    fn matches(&self, other: &Value) -> bool {
        find(&self.json_path, &self.json).is_some_and(|result| {
            !php2rs_compatibility_tools::value::compare::loose_equals(&list(result), other)
        })
    }
}
