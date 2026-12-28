//! `Test\\JsonPathSame`.
//!
//! Upstream: symfony/json-path Test/JsonPathSame.php

use php2rs_compatibility_tools::value::Value;

use super::{Constraint, find, list};
use crate::json_path::JsonPath;

/// `JsonPathSame`.
#[derive(Debug, Clone)]
pub struct JsonPathSame {
    json_path: JsonPath,
    json: String,
}

impl JsonPathSame {
    /// `new JsonPathSame($jsonPath, $json)`.
    pub fn new(json_path: impl Into<JsonPath>, json: impl Into<String>) -> Self {
        Self {
            json_path: json_path.into(),
            json: json.into(),
        }
    }
}

impl Constraint for JsonPathSame {
    fn to_string(&self) -> String {
        format!("is identical to JSON path \"{}\" result", self.json_path)
    }

    fn matches(&self, other: &Value) -> bool {
        find(&self.json_path, &self.json).is_some_and(|result| list(result) == *other)
    }
}
