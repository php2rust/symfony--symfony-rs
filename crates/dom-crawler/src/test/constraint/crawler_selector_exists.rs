//! Port of Symfony\Component\DomCrawler\Test\Constraint\CrawlerSelectorExists.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Test/Constraint/CrawlerSelectorExists.php

use super::Constraint;
use crate::crawler::Crawler;
use crate::error::Error;

/// `CrawlerSelectorExists`.
#[derive(Debug, Clone)]
pub struct CrawlerSelectorExists {
    selector: String,
}

impl CrawlerSelectorExists {
    #[must_use]
    pub fn new(selector: &str) -> Self {
        Self {
            selector: selector.to_owned(),
        }
    }
}

impl Constraint for CrawlerSelectorExists {
    fn to_string(&mut self) -> String {
        format!("matches selector \"{}\"", self.selector)
    }

    fn matches(&mut self, crawler: &Crawler) -> Result<bool, Error> {
        Ok(0 < crawler.filter(&self.selector)?.count())
    }

    fn failure_description(&mut self, _crawler: &Crawler) -> Result<String, Error> {
        Ok(format!("the Crawler {}", self.to_string()))
    }
}
