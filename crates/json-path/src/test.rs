//! PHPUnit assertions on the result of a JSON path: the
//! `JsonPathAssertionsTrait` methods and their constraints.
//!
//! Upstream: none

pub mod json_path_assertions_trait;
pub mod json_path_contains;
pub mod json_path_count;
pub mod json_path_equals;
pub mod json_path_not_contains;
pub mod json_path_not_equals;
pub mod json_path_not_same;
pub mod json_path_same;

pub use json_path_assertions_trait::{
    AssertionFailedError, assert_json_path_contains, assert_json_path_count,
    assert_json_path_equals, assert_json_path_not_contains, assert_json_path_not_equals,
    assert_json_path_not_same, assert_json_path_same,
};
use php2rs_compatibility_tools::value::Value;

use crate::json_crawler::JsonCrawler;
use crate::json_crawler_interface::JsonCrawlerInterface;
use crate::json_path::JsonPath;

/// `PHPUnit\Framework\Constraint\Constraint`.
pub trait Constraint {
    /// `toString()`.
    fn to_string(&self) -> String;

    /// `matches($other)`.
    fn matches(&self, other: &Value) -> bool;
}

/// `(new JsonCrawler($json))->find($jsonPath)`; a crawl that throws is no
/// match, the exception reaching PHPUnit as an error instead.
fn find(json_path: &JsonPath, json: &str) -> Option<Vec<Value>> {
    JsonCrawler::new(json).find(json_path.clone()).ok()
}

/// The nodes as a PHP list.
fn list(nodes: Vec<Value>) -> Value {
    Value::Array(php2rs_compatibility_tools::value::PhpArray::list(nodes))
}
