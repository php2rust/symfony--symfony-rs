//! Port of Symfony\Component\BrowserKit\Test\Constraint\BrowserHistoryIsOnFirstPage.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Test/Constraint/BrowserHistoryIsOnFirstPage.php
//!
//! The argument is a browser by type, so upstream's `LogicException` for
//! another value has no counterpart.

use super::{Browser, Constraint};

/// `BrowserHistoryIsOnFirstPage`.
#[derive(Debug, Clone, Copy, Default)]
pub struct BrowserHistoryIsOnFirstPage;

impl Constraint for BrowserHistoryIsOnFirstPage {
    fn to_string(&self) -> String {
        "is on the first page".to_owned()
    }

    fn matches(&self, browser: &mut dyn Browser) -> bool {
        browser.history().is_first_page()
    }

    fn failure_description(&self) -> String {
        format!("the Browser history {}", self.to_string())
    }
}
