//! `Test\\JsonPathNotSame`.
//!
//! Upstream: symfony/json-path Test/JsonPathNotSame.php

use php2rs_compatibility_tools::value::Value;

use super::{Constraint, find, list};
use crate::json_path::JsonPath;

/// `JsonPathNotSame`.
#[derive(Debug, Clone)]
pub struct JsonPathNotSame {
    json_path: JsonPath,
    json: String,
}

impl JsonPathNotSame {
    /// `new JsonPathNotSame($jsonPath, $json)`.
    pub fn new(json_path: impl Into<JsonPath>, json: impl Into<String>) -> Self {
        Self {
            json_path: json_path.into(),
            json: json.into(),
        }
    }
}

impl Constraint for JsonPathNotSame {
    fn to_string(&self) -> String {
        format!(
            "is not identical to JSON path \"{}\" result",
            self.json_path
        )
    }

    fn matches(&self, other: &Value) -> bool {
        find(&self.json_path, &self.json).is_some_and(|result| list(result) != *other)
    }
}
