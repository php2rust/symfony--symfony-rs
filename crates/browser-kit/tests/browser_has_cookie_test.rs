//! Port of Symfony\Component\BrowserKit\Tests\Test\Constraint\BrowserHasCookieTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Tests/Test/Constraint/BrowserHasCookieTest.php

use php2rs_rustfony_browser_kit::test::constraint::{Browser, BrowserHasCookie, Constraint};
use php2rs_rustfony_browser_kit::{Cookie, CookieJar, History};

/// The stub browser of the upstream tests: only `getCookieJar()`.
pub struct StubBrowser {
    history: History,
    jar: CookieJar,
}

impl Browser for StubBrowser {
    fn history(&self) -> &History {
        &self.history
    }

    fn cookie_jar(&mut self) -> &mut CookieJar {
        &mut self.jar
    }
}

/// `getBrowser()`: a jar with `foo=bar` on `example.com/path`.
pub fn get_browser() -> StubBrowser {
    let mut jar = CookieJar::new();
    jar.set(
        Cookie::with(
            "foo",
            Some("bar"),
            None,
            Some("/path"),
            "example.com",
            false,
            true,
            false,
            None,
        )
        .unwrap(),
    );
    StubBrowser {
        history: History::new(),
        jar,
    }
}

#[test]
fn testConstraint() {
    let mut browser = get_browser();
    let constraint = BrowserHasCookie::new("foo", "/path", None);
    assert!(constraint.evaluate(&mut browser, "", true).unwrap());
    let constraint = BrowserHasCookie::new("foo", "/path", Some("example.com"));
    assert!(constraint.evaluate(&mut browser, "", true).unwrap());
    let constraint = BrowserHasCookie::new("bar", "/", None);
    assert!(!constraint.evaluate(&mut browser, "", true).unwrap());

    let error = constraint.evaluate(&mut browser, "", false).unwrap_err();
    assert_eq!(
        error.message(),
        "Failed asserting that the Browser has cookie \"bar\"."
    );
}

#[test]
fn testConstraintWithWrongPath() {
    let mut browser = get_browser();
    let constraint = BrowserHasCookie::new("foo", "/other", None);
    let error = constraint.evaluate(&mut browser, "", false).unwrap_err();
    assert_eq!(
        error.message(),
        "Failed asserting that the Browser has cookie \"foo\" with path \"/other\"."
    );
}

#[test]
fn testConstraintWithWrongDomain() {
    let mut browser = get_browser();
    let constraint = BrowserHasCookie::new("foo", "/path", Some("example.org"));
    let error = constraint.evaluate(&mut browser, "", false).unwrap_err();
    assert_eq!(
        error.message(),
        "Failed asserting that the Browser has cookie \"foo\" with path \"/path\" for domain \"example.org\"."
    );
}
