//! Port of Symfony\Component\BrowserKit\Tests\Test\Constraint\BrowserCookieValueSameTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Tests/Test/Constraint/BrowserCookieValueSameTest.php

use php2rs_rustfony_browser_kit::Error;
use php2rs_rustfony_browser_kit::test::constraint::{BrowserCookieValueSame, Constraint};

use crate::browser_has_cookie_test::get_browser;

#[test]
fn testConstraint() {
    let mut browser = get_browser();
    let constraint = BrowserCookieValueSame::new("foo", "bar", false, "/path", None);
    assert!(constraint.evaluate(&mut browser, "", true).unwrap());
    let constraint = BrowserCookieValueSame::new("foo", "bar", true, "/path", None);
    assert!(constraint.evaluate(&mut browser, "", true).unwrap());
    let constraint = BrowserCookieValueSame::new("foo", "babar", false, "/path", None);
    assert!(!constraint.evaluate(&mut browser, "", true).unwrap());

    let error = constraint.evaluate(&mut browser, "", false).unwrap_err();
    assert!(matches!(error, Error::ExpectationFailed(_)));
    assert_eq!(
        error.message(),
        "Failed asserting that the Browser has cookie \"foo\" with path \"/path\" with value \"babar\"."
    );
}
