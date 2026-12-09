//! Port of Symfony\Component\DomCrawler\Test\Constraint\CrawlerSelectorAttributeValueSame.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Test/Constraint/CrawlerSelectorAttributeValueSame.php

use super::{Constraint, trim};
use crate::crawler::Crawler;
use crate::error::Error;

/// `CrawlerSelectorAttributeValueSame`.
#[derive(Debug, Clone)]
pub struct CrawlerSelectorAttributeValueSame {
    selector: String,
    attribute: String,
    expected_text: String,
}

impl CrawlerSelectorAttributeValueSame {
    #[must_use]
    pub fn new(selector: &str, attribute: &str, expected_text: &str) -> Self {
        Self {
            selector: selector.to_owned(),
            attribute: attribute.to_owned(),
            expected_text: expected_text.to_owned(),
        }
    }
}

impl Constraint for CrawlerSelectorAttributeValueSame {
    fn to_string(&mut self) -> String {
        format!(
            "has a node matching selector \"{}\" with attribute \"{}\" of value \"{}\"",
            self.selector, self.attribute, self.expected_text
        )
    }

    fn matches(&mut self, crawler: &Crawler) -> Result<bool, Error> {
        let crawler = crawler.filter(&self.selector)?;
        if crawler.count() == 0 {
            return Ok(false);
        }
        let value = crawler.attr(&self.attribute, None)?.unwrap_or_default();
        Ok(self.expected_text == trim(&value))
    }

    fn failure_description(&mut self, _crawler: &Crawler) -> Result<String, Error> {
        Ok(format!("the Crawler {}", self.to_string()))
    }
}
