//! `Test\\JsonPathCount`.
//!
//! Upstream: symfony/json-path Test/JsonPathCount.php

use php2rs_compatibility_tools::value::Value;

use super::{Constraint, find};
use crate::json_path::JsonPath;

/// `JsonPathCount`.
#[derive(Debug, Clone)]
pub struct JsonPathCount {
    json_path: JsonPath,
    json: String,
}

impl JsonPathCount {
    /// `new JsonPathCount($jsonPath, $json)`.
    pub fn new(json_path: impl Into<JsonPath>, json: impl Into<String>) -> Self {
        Self {
            json_path: json_path.into(),
            json: json.into(),
        }
    }
}

impl Constraint for JsonPathCount {
    fn to_string(&self) -> String {
        format!("matches expected count of JSON path \"{}\"", self.json_path)
    }

    fn matches(&self, other: &Value) -> bool {
        find(&self.json_path, &self.json).is_some_and(|result| matches!(other, Value::Int(count) if usize::try_from(*count).is_ok_and(|count| count == result.len())))
    }
}
