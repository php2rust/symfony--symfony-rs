//! Port of `Tests/Authenticator/Passport/Badge/AuthenticationMethodBadgeTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/Passport/Badge/AuthenticationMethodBadgeTest.php

use php2rs_rustfony_security_http::authenticator::passport::badge::{
    AuthenticationMethodBadge, BadgeInterface,
};
use symfony_security_core::authentication::authentication_method::{ONE_TIME_PASSWORD, PASSWORD};

#[test]
fn testItListsEachMethodOnce() {
    let badge = AuthenticationMethodBadge::new([PASSWORD, ONE_TIME_PASSWORD, PASSWORD]).unwrap();

    assert_eq!(vec![PASSWORD, ONE_TIME_PASSWORD], badge.methods);
    assert!(badge.is_resolved());
}

#[test]
fn testItRequiresAMethod() {
    let e = AuthenticationMethodBadge::new(Vec::<String>::new()).unwrap_err();
    assert!(e.is_a("InvalidArgumentException"));
}
