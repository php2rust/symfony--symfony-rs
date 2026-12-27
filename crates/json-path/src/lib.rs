//! Port of symfony/json-path: crawls JSON documents with RFC 9535
//! `JSONPath` queries.
//!
//! Upstream: none

pub mod attribute;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod exception;
pub mod function_return_type;
pub mod functions;
pub mod json_crawler;
pub mod json_crawler_interface;
pub mod json_path;
pub mod json_path_crawler;
pub mod json_path_crawler_interface;
pub mod json_path_utils;
mod php;
pub mod test;
pub mod tokenizer;

pub use exception::{Error, Result};
pub use function_return_type::FunctionReturnType;
pub use functions::{
    FunctionMetadata, FunctionsLocator, FunctionsProvider, JsonPathFunction, Nothing,
};
pub use json_crawler::{JsonCrawler, Raw};
pub use json_crawler_interface::JsonCrawlerInterface;
pub use json_path::JsonPath;
pub use json_path_crawler::JsonPathCrawler;
pub use json_path_crawler_interface::JsonPathCrawlerInterface;
