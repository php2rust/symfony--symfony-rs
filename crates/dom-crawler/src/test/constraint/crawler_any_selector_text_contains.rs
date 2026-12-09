//! Port of Symfony\Component\DomCrawler\Test\Constraint\CrawlerAnySelectorTextContains.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Test/Constraint/CrawlerAnySelectorTextContains.php
//!
//! The argument is a [`Crawler`] by type, so upstream's check that it is
//! one has no counterpart.

use super::Constraint;
use crate::crawler::Crawler;
use crate::error::Error;

/// `CrawlerAnySelectorTextContains`.
#[derive(Debug, Clone)]
pub struct CrawlerAnySelectorTextContains {
    has_node: bool,
    selector: String,
    expected_text: String,
}

impl CrawlerAnySelectorTextContains {
    #[must_use]
    pub fn new(selector: &str, expected_text: &str) -> Self {
        Self {
            has_node: false,
            selector: selector.to_owned(),
            expected_text: expected_text.to_owned(),
        }
    }
}

impl Constraint for CrawlerAnySelectorTextContains {
    fn to_string(&mut self) -> String {
        if self.has_node {
            return format!(
                "the text of any node matching selector \"{}\" contains \"{}\"",
                self.selector, self.expected_text
            );
        }
        format!(
            "the Crawler has a node matching selector \"{}\"",
            self.selector
        )
    }

    fn matches(&mut self, crawler: &Crawler) -> Result<bool, Error> {
        let crawler = crawler.filter(&self.selector)?;
        if crawler.count() == 0 {
            self.has_node = false;
            return Ok(false);
        }
        self.has_node = true;
        let nodes = crawler.each(|node, _| node.text(None, true));
        let mut matches = 0;
        for node in nodes {
            if node?.contains(&self.expected_text) {
                matches += 1;
            }
        }
        Ok(0 < matches)
    }
}
