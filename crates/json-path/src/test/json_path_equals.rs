//! `Test\\JsonPathEquals`.
//!
//! Upstream: symfony/json-path Test/JsonPathEquals.php

use php2rs_compatibility_tools::value::Value;

use super::{Constraint, find, list};
use crate::json_path::JsonPath;

/// `JsonPathEquals`.
#[derive(Debug, Clone)]
pub struct JsonPathEquals {
    json_path: JsonPath,
    json: String,
}

impl JsonPathEquals {
    /// `new JsonPathEquals($jsonPath, $json)`.
    pub fn new(json_path: impl Into<JsonPath>, json: impl Into<String>) -> Self {
        Self {
            json_path: json_path.into(),
            json: json.into(),
        }
    }
}

impl Constraint for JsonPathEquals {
    fn to_string(&self) -> String {
        format!("equals JSON path \"{}\" result", self.json_path)
    }

    fn matches(&self, other: &Value) -> bool {
        find(&self.json_path, &self.json).is_some_and(|result| {
            php2rs_compatibility_tools::value::compare::loose_equals(&list(result), other)
        })
    }
}
