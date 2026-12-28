//! `JsonCrawlerInterface`.
//!
//! Upstream: symfony/json-path JsonCrawlerInterface.php

use php2rs_compatibility_tools::value::Value;

use crate::exception::Result;
use crate::json_path::JsonPath;

/// `JsonCrawlerInterface`.
pub trait JsonCrawlerInterface {
    /// `find($query)`: the nodes the query selects, objects converted to
    /// arrays.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the JSON cannot be decoded, a
    /// `JsonCrawlerException` when a syntax error occurs in the path.
    fn find(&mut self, query: impl Into<JsonPath>) -> Result<Vec<Value>>;
}
