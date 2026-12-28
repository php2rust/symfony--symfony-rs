//! Port of `Tests/Authenticator/Debug/UnsupportedReasonsTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/Debug/UnsupportedReasonsTest.php

use php2rs_rustfony_security_http::authenticator::debug::UnsupportedReasons;

#[test]
fn testEmptyByDefault() {
    assert_eq!(0, UnsupportedReasons::default().all().len());
}

#[test]
fn testAddKeepsTheOrder() {
    let reasons = UnsupportedReasons::default();
    reasons.add("the request is not a POST");
    reasons.add("the request has no \"Content-Type\" header");

    assert_eq!(
        vec![
            "the request is not a POST",
            "the request has no \"Content-Type\" header"
        ],
        reasons.all()
    );
}
