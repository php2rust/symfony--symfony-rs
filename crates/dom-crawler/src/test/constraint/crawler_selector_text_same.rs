//! Port of Symfony\Component\DomCrawler\Test\Constraint\CrawlerSelectorTextSame.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Test/Constraint/CrawlerSelectorTextSame.php

use super::{Constraint, trim};
use crate::crawler::Crawler;
use crate::error::Error;

/// `CrawlerSelectorTextSame`.
#[derive(Debug, Clone)]
pub struct CrawlerSelectorTextSame {
    selector: String,
    expected_text: String,
}

impl CrawlerSelectorTextSame {
    #[must_use]
    pub fn new(selector: &str, expected_text: &str) -> Self {
        Self {
            selector: selector.to_owned(),
            expected_text: expected_text.to_owned(),
        }
    }
}

impl Constraint for CrawlerSelectorTextSame {
    fn to_string(&mut self) -> String {
        format!(
            "has a node matching selector \"{}\" with content \"{}\"",
            self.selector, self.expected_text
        )
    }

    fn matches(&mut self, crawler: &Crawler) -> Result<bool, Error> {
        let crawler = crawler.filter(&self.selector)?;
        if crawler.count() == 0 {
            return Ok(false);
        }
        Ok(self.expected_text == trim(&crawler.text(None, true)?))
    }

    fn failure_description(&mut self, _crawler: &Crawler) -> Result<String, Error> {
        Ok(format!("the Crawler {}", self.to_string()))
    }
}
