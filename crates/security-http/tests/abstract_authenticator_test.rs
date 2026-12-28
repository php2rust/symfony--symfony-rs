//! Port of `Tests/Authenticator/AbstractAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/AbstractAuthenticatorTest.php

use std::sync::Arc;

use php2rs_rustfony_security_http::authenticator::abstract_authenticator;
use php2rs_rustfony_security_http::authenticator::passport::Passport;
use php2rs_rustfony_security_http::authenticator::passport::badge::UserBadge;
use php2rs_rustfony_security_http::authenticator::token::PostAuthenticationToken;
use symfony_security_core::user::in_memory_user::InMemoryUser;

#[test]
fn testCreateToken() {
    // ConcreteAuthenticator::createToken() calls parent::createToken().
    let user_badge = UserBadge::with_loader("dummy", |_, _| {
        Ok(Some(Arc::new(
            InMemoryUser::new(Some("robin"), Some("hood"), Vec::new(), true).unwrap(),
        )))
    })
    .unwrap();
    let mut passport = Passport::self_validating(user_badge, Vec::new());

    let token = abstract_authenticator::create_token(&mut passport, "dummy").unwrap();
    assert!(
        (&*token as &dyn std::any::Any)
            .downcast_ref::<PostAuthenticationToken>()
            .is_some()
    );
}
