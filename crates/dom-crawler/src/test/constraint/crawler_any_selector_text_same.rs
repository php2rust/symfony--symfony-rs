//! Port of Symfony\Component\DomCrawler\Test\Constraint\CrawlerAnySelectorTextSame.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Test/Constraint/CrawlerAnySelectorTextSame.php
//!
//! The argument is a [`Crawler`] by type, so upstream's check that it is
//! one has no counterpart.

use super::{Constraint, trim};
use crate::crawler::Crawler;
use crate::error::Error;

/// `CrawlerAnySelectorTextSame`.
#[derive(Debug, Clone)]
pub struct CrawlerAnySelectorTextSame {
    selector: String,
    expected_text: String,
}

impl CrawlerAnySelectorTextSame {
    #[must_use]
    pub fn new(selector: &str, expected_text: &str) -> Self {
        Self {
            selector: selector.to_owned(),
            expected_text: expected_text.to_owned(),
        }
    }
}

impl Constraint for CrawlerAnySelectorTextSame {
    fn to_string(&mut self) -> String {
        format!(
            "has at least a node matching selector \"{}\" with content \"{}\"",
            self.selector, self.expected_text
        )
    }

    fn matches(&mut self, crawler: &Crawler) -> Result<bool, Error> {
        let crawler = crawler.filter(&self.selector)?;
        if crawler.count() == 0 {
            return Ok(false);
        }
        let nodes = crawler.each(|node, _| node.text(None, true));
        for node in nodes {
            if trim(&node?) == self.expected_text {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn failure_description(&mut self, _crawler: &Crawler) -> Result<String, Error> {
        Ok(format!("the Crawler {}", self.to_string()))
    }
}
