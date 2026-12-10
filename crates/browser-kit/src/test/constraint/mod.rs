//! `Symfony\Component\BrowserKit\Test\Constraint`, and [`Constraint`]:
//! what these classes use of PHPUnit's `Constraint` (`evaluate()`, which
//! fails with "Failed asserting that ...").
//!
//! Upstream: none

pub mod browser_cookie_value_same;
pub mod browser_has_cookie;
pub mod browser_history_is_on_first_page;
pub mod browser_history_is_on_last_page;

use std::fmt::Write as _;

pub use browser_cookie_value_same::BrowserCookieValueSame;
pub use browser_has_cookie::BrowserHasCookie;
pub use browser_history_is_on_first_page::BrowserHistoryIsOnFirstPage;
pub use browser_history_is_on_last_page::BrowserHistoryIsOnLastPage;

use crate::abstract_browser::{AbstractBrowser, Client};
use crate::cookie_jar::CookieJar;
use crate::error::Error;
use crate::history::History;

/// What the constraints read of an `AbstractBrowser`.
pub trait Browser {
    /// `getHistory()`.
    fn history(&self) -> &History;
    /// `getCookieJar()`.
    fn cookie_jar(&mut self) -> &mut CookieJar;
}

impl<C: Client> Browser for AbstractBrowser<C> {
    fn history(&self) -> &History {
        self.get_history()
    }

    fn cookie_jar(&mut self) -> &mut CookieJar {
        self.get_cookie_jar()
    }
}

/// A PHPUnit constraint on a browser.
pub trait Constraint {
    /// `toString()`.
    fn to_string(&self) -> String;

    /// `matches()`.
    fn matches(&self, browser: &mut dyn Browser) -> bool;

    /// `failureDescription()`.
    fn failure_description(&self) -> String;

    /// `evaluate($browser, $description, $returnResult)`: with
    /// `return_result`, whether it matches; else `Ok(true)` or
    /// [`Error::ExpectationFailed`].
    ///
    /// # Errors
    ///
    /// The browser does not match (without `return_result`).
    fn evaluate(
        &self,
        browser: &mut dyn Browser,
        description: &str,
        return_result: bool,
    ) -> Result<bool, Error> {
        let success = self.matches(browser);
        if return_result || success {
            return Ok(success);
        }
        let mut message = String::new();
        if !description.is_empty() {
            message.push_str(description);
            message.push('\n');
        }
        message.push_str("Failed asserting that ");
        message.push_str(&self.failure_description());
        message.push('.');
        Err(Error::ExpectationFailed(message))
    }
}

/// `has cookie "name" [with path "path"] [for domain "domain"]`.
fn cookie_description(name: &str, path: &str, domain: Option<&str>) -> String {
    let mut str = format!("has cookie \"{name}\"");
    if "/" != path {
        let _ = write!(str, " with path \"{path}\"");
    }
    if let Some(domain) = domain.filter(|d| crate::php::truthy_str(d)) {
        let _ = write!(str, " for domain \"{domain}\"");
    }
    str
}
