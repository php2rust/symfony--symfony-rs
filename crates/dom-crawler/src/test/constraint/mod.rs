//! `Symfony\Component\DomCrawler\Test\Constraint`, and [`Constraint`]:
//! what these classes use of PHPUnit's `Constraint` (`evaluate()`, which
//! fails with "Failed asserting that ...").
//!
//! Upstream: none

pub mod crawler_any_selector_text_contains;
pub mod crawler_any_selector_text_same;
pub mod crawler_selector_attribute_value_same;
pub mod crawler_selector_count;
pub mod crawler_selector_exists;
pub mod crawler_selector_text_contains;
pub mod crawler_selector_text_same;

pub use crawler_any_selector_text_contains::CrawlerAnySelectorTextContains;
pub use crawler_any_selector_text_same::CrawlerAnySelectorTextSame;
pub use crawler_selector_attribute_value_same::CrawlerSelectorAttributeValueSame;
pub use crawler_selector_count::CrawlerSelectorCount;
pub use crawler_selector_exists::CrawlerSelectorExists;
pub use crawler_selector_text_contains::CrawlerSelectorTextContains;
pub use crawler_selector_text_same::CrawlerSelectorTextSame;

use crate::crawler::Crawler;
use crate::error::Error;

/// A PHPUnit constraint on a crawler.
pub trait Constraint {
    /// `toString()`.
    fn to_string(&mut self) -> String;

    /// `matches()`.
    ///
    /// # Errors
    ///
    /// The selector is not valid CSS.
    fn matches(&mut self, crawler: &Crawler) -> Result<bool, Error>;

    /// `failureDescription()`.
    ///
    /// # Errors
    ///
    /// The selector is not valid CSS.
    fn failure_description(&mut self, crawler: &Crawler) -> Result<String, Error> {
        let _ = crawler;
        Ok(self.to_string())
    }

    /// `evaluate($crawler, $description, $returnResult)`: with
    /// `return_result`, whether it matches; else `Ok(true)` or
    /// [`Error::ExpectationFailed`].
    ///
    /// # Errors
    ///
    /// The crawler does not match (without `return_result`), or the
    /// selector is not valid CSS.
    fn evaluate(
        &mut self,
        crawler: &Crawler,
        description: &str,
        return_result: bool,
    ) -> Result<bool, Error> {
        let success = self.matches(crawler)?;
        if return_result || success {
            return Ok(success);
        }
        let mut message = String::new();
        if !description.is_empty() {
            message.push_str(description);
            message.push('\n');
        }
        message.push_str("Failed asserting that ");
        message.push_str(&self.failure_description(crawler)?);
        message.push('.');
        Err(Error::ExpectationFailed(message))
    }
}

/// PHP's `trim()`.
pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
}
