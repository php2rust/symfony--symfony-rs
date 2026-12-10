//! Port of Symfony\Component\BrowserKit\Test\Constraint\BrowserHistoryIsOnLastPage.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Test/Constraint/BrowserHistoryIsOnLastPage.php
//!
//! The argument is a browser by type, so upstream's `LogicException` for
//! another value has no counterpart.

use super::{Browser, Constraint};

/// `BrowserHistoryIsOnLastPage`.
#[derive(Debug, Clone, Copy, Default)]
pub struct BrowserHistoryIsOnLastPage;

impl Constraint for BrowserHistoryIsOnLastPage {
    fn to_string(&self) -> String {
        "is on the last page".to_owned()
    }

    fn matches(&self, browser: &mut dyn Browser) -> bool {
        browser.history().is_last_page()
    }

    fn failure_description(&self) -> String {
        format!("the Browser history {}", self.to_string())
    }
}
