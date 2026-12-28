//! Port of Symfony\Bundle\FrameworkBundle\Tests\Test\BrowserKitAssertionsTraitTest.php.
//!
//! The anonymous browser, whose request gives a page that holds the
//! marker, is the stubbed client of `web_test_case_test` with that page as
//! its response. The client and the default verbose mode are kept per
//! thread, and each test has its own thread (upstream: its own process).
//!
//! Upstream: symfony/framework-bundle Tests/Test/BrowserKitAssertionsTraitTest.php

use php2rs_rustfony_framework_bundle::test::web_test_assertions as tester;

use crate::web_test_case_test::{failure, get_response_tester, response};

const RESPONSE_BODY_MARKER: &str = "verbose-body-marker";

/// `self::getClient($this->createDummyBrowser())`.
fn set_dummy_browser() {
    get_response_tester(response(
        &format!("<html><body>{RESPONSE_BODY_MARKER}</body></html>"),
        200,
        &[("Content-Type", "text/html")],
    ));
}

fn capture_failure_message(verbose: Option<bool>) -> String {
    failure(tester::assert_response_status_code_same(500, "", verbose))
}

#[test]
fn testFailureMessageIsNotVerboseByDefault() {
    set_dummy_browser();

    assert!(!capture_failure_message(None).contains(RESPONSE_BODY_MARKER));
}

#[test]
fn testPerAssertionVerboseArgumentOptsIntoVerboseFailureMessage() {
    set_dummy_browser();

    assert!(capture_failure_message(Some(true)).contains(RESPONSE_BODY_MARKER));
}

#[test]
fn testExplicitSetterOptsIntoVerboseFailureMessage() {
    tester::set_browser_kit_assertions_as_verbose(true);
    set_dummy_browser();

    assert!(capture_failure_message(None).contains(RESPONSE_BODY_MARKER));
}
