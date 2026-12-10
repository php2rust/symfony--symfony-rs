//! Port of Symfony\Component\DomCrawler\Test\Constraint\CrawlerSelectorTextContains.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Test/Constraint/CrawlerSelectorTextContains.php

use super::Constraint;
use crate::crawler::Crawler;
use crate::error::Error;

/// `CrawlerSelectorTextContains`.
#[derive(Debug, Clone)]
pub struct CrawlerSelectorTextContains {
    has_node: bool,
    node_text: String,
    selector: String,
    expected_text: String,
}

impl CrawlerSelectorTextContains {
    #[must_use]
    pub fn new(selector: &str, expected_text: &str) -> Self {
        Self {
            has_node: false,
            node_text: String::new(),
            selector: selector.to_owned(),
            expected_text: expected_text.to_owned(),
        }
    }
}

impl Constraint for CrawlerSelectorTextContains {
    fn to_string(&mut self) -> String {
        if self.has_node {
            return format!(
                "the text \"{}\" of the node matching selector \"{}\" contains \"{}\"",
                self.node_text, self.selector, self.expected_text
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
        self.node_text = crawler.text(None, true)?;
        Ok(self.node_text.contains(&self.expected_text))
    }
}
