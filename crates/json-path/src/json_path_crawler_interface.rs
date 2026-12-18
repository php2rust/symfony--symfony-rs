//! `JsonPathCrawlerInterface`.
//!
//! Upstream: symfony/json-path JsonPathCrawlerInterface.php

use crate::json_crawler::{JsonCrawler, Raw};

/// `JsonPathCrawlerInterface`.
pub trait JsonPathCrawlerInterface {
    /// `crawl($raw)`.
    fn crawl(&self, raw: impl Into<Raw>) -> JsonCrawler;
}
