//! Port of Symfony\Component\DomCrawler\Test\Constraint\CrawlerSelectorCount.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Test/Constraint/CrawlerSelectorCount.php

use super::Constraint;
use crate::crawler::Crawler;
use crate::error::Error;

/// `CrawlerSelectorCount`.
#[derive(Debug, Clone)]
pub struct CrawlerSelectorCount {
    count: usize,
    selector: String,
}

impl CrawlerSelectorCount {
    #[must_use]
    pub fn new(count: usize, selector: &str) -> Self {
        Self {
            count,
            selector: selector.to_owned(),
        }
    }
}

impl Constraint for CrawlerSelectorCount {
    fn to_string(&mut self) -> String {
        format!("selector \"{}\" count is \"{}\"", self.selector, self.count)
    }

    fn matches(&mut self, crawler: &Crawler) -> Result<bool, Error> {
        Ok(self.count == crawler.filter(&self.selector)?.count())
    }

    fn failure_description(&mut self, crawler: &Crawler) -> Result<String, Error> {
        Ok(format!(
            "the Crawler selector \"{}\" was expected to be found {} time(s) but was found {} time(s)",
            self.selector,
            self.count,
            crawler.filter(&self.selector)?.count()
        ))
    }
}
