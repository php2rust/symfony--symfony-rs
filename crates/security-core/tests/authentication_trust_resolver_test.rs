//! Port of Tests/Authentication/AuthenticationTrustResolverTest.php.
//!
//! Upstream: symfony/security-core Tests/Authentication/AuthenticationTrustResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use php2rs_rustfony_security_core::authentication::token::remember_me_token::REMEMBER_ME_TOKEN;
use php2rs_rustfony_security_core::authentication::token::{
    RememberMeToken, SwitchUserToken, TokenInterface, TokenRef, UsernamePasswordToken,
};
use php2rs_rustfony_security_core::authentication::{
    AuthenticationTrustResolver, AuthenticationTrustResolverInterface, authentication_method,
};
use php2rs_rustfony_security_core::exception::Error;
use php2rs_rustfony_security_core::user::UserRef;
use symfony_clock::MockClock;
use symfony_deprecation_contracts::collect;

use crate::common::{ConcreteToken, proofs, roles, user, user_token};
use crate::mocks::CustomTrustResolver;

/// `class FakeCustomToken implements TokenInterface`: its user is a new
/// `InMemoryUser`, its other methods return nothing.
#[derive(Debug)]
pub(crate) struct FakeCustomToken;

impl PhpObject for FakeCustomToken {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Security\\Core\\Tests\\Authentication\\FakeCustomToken"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl TokenInterface for FakeCustomToken {
    fn to_string(&self) -> String {
        String::new()
    }

    fn get_user_identifier(&self) -> String {
        String::new()
    }

    fn get_role_names(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_user(&self) -> Option<UserRef> {
        Some(user("wouter", Some(""), &["ROLE_USER"]))
    }

    fn set_user(&self, _user: UserRef) -> Result<(), Error> {
        Ok(())
    }

    fn get_attributes(&self) -> PhpArray {
        PhpArray::new()
    }

    fn set_attributes(&self, _attributes: PhpArray) -> Result<(), Error> {
        Ok(())
    }

    fn has_attribute(&self, _name: &str) -> bool {
        false
    }

    fn get_attribute(&self, _name: &str) -> Result<Value, Error> {
        Ok(Value::Null)
    }

    fn set_attribute(&self, _name: &str, _value: Value) -> Result<(), Error> {
        Ok(())
    }

    fn serialize_data(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `class RealCustomRememberMeToken extends RememberMeToken`, whose
/// constructor does not call the parent's.
fn real_custom_remember_me_token() -> TokenRef {
    let mut token = ConcreteToken::new(Vec::new());
    token.class =
        "Symfony\\Component\\Security\\Core\\Tests\\Authentication\\RealCustomRememberMeToken";
    token.parents.push(REMEMBER_ME_TOKEN);
    token.into_ref()
}

fn get_remember_me_token() -> TokenRef {
    let user = user("wouter", Some(""), &["ROLE_USER"]);

    RememberMeToken::new(user, "main").unwrap().into_ref()
}

fn fake() -> TokenRef {
    Arc::new(FakeCustomToken)
}

#[test]
fn testIsRememberMe() {
    let resolver = AuthenticationTrustResolver::default();

    assert!(!resolver.is_remember_me(None));
    assert!(!resolver.is_remember_me(Some(&*fake())));
    assert!(resolver.is_remember_me(Some(&*real_custom_remember_me_token())));
    assert!(resolver.is_remember_me(Some(&*get_remember_me_token())));
}

/// `new MockClock('2026-09-13 12:00:00')`.
fn mock_clock() -> Arc<MockClock> {
    Arc::new(MockClock::new("2026-09-13 12:00:00", None).unwrap())
}

#[test]
fn testIsAuthenticatedRecently() {
    let clock = mock_clock();
    let resolver = AuthenticationTrustResolver::new(900, 300, Some(clock.clone()));
    let recently = |token: Option<&TokenRef>| {
        resolver
            .is_authenticated_recently(token.map(|token| &**token))
            .unwrap()
    };

    assert!(!recently(None));

    // a token that never went through an interactive login carries no stamp
    assert!(!recently(Some(&get_username_password_token())));

    let fresh = get_username_password_token();
    let now = clock.now().get_timestamp();
    proofs(&fresh, &[(authentication_method::UNSPECIFIED, now)]);
    assert!(recently(Some(&fresh)));

    clock.sleep(900).unwrap();
    assert!(recently(Some(&fresh)));
    clock.sleep(1).unwrap();
    assert!(!recently(Some(&fresh)));
}

#[test]
fn testTheMostRecentProofDecidesRecency() {
    let clock = mock_clock();
    let now = clock.now().get_timestamp();
    let resolver = AuthenticationTrustResolver::new(900, 300, Some(clock));
    let token = get_username_password_token();

    for (password, recent) in [(now - 60, true), (now - 901, false)] {
        proofs(
            &token,
            &[
                (authentication_method::ONE_TIME_PASSWORD, now - 7200),
                (authentication_method::PASSWORD, password),
            ],
        );
        assert_eq!(
            Some(recent),
            resolver.is_authenticated_recently(Some(&*token))
        );
    }
}

#[test]
fn testAnEmptyProofsMapIsNotRecent() {
    let resolver = AuthenticationTrustResolver::default();
    let token = get_username_password_token();
    proofs(&token, &[]);

    assert_eq!(
        Some(false),
        resolver.is_authenticated_recently(Some(&*token))
    );
}

#[test]
fn testATokenWithoutTheProofsMethodsIsDeprecatedAndNeverRecent() {
    let (recent, deprecations) = collect(|| {
        AuthenticationTrustResolver::default().is_authenticated_recently(Some(&*fake()))
    });

    assert_eq!(Some(false), recent);
    assert_eq!(1, deprecations.len());
    assert_eq!(
        "Since symfony/security-core 8.2: Not implementing \"Symfony\\Component\\Security\\Core\\Tests\\Authentication\\FakeCustomToken::getAuthenticationProofs()\" is deprecated, the method will be added to \"Symfony\\Component\\Security\\Core\\Authentication\\Token\\TokenInterface\" in 9.0; no authentication proof is read until then.",
        String::from_utf8_lossy(&deprecations[0].message)
    );
}

#[test]
fn testIsAuthenticatedVeryRecently() {
    let clock = mock_clock();
    let resolver = AuthenticationTrustResolver::new(900, 60, Some(clock.clone()));
    let very_recently = |token: Option<&TokenRef>| {
        resolver
            .is_authenticated_very_recently(token.map(|token| &**token))
            .unwrap()
    };

    assert!(!very_recently(None));
    assert!(!very_recently(Some(&get_username_password_token())));

    let fresh = get_username_password_token();
    let now = clock.now().get_timestamp();
    proofs(&fresh, &[(authentication_method::UNSPECIFIED, now)]);
    assert!(very_recently(Some(&fresh)));

    clock.sleep(60).unwrap();
    assert!(very_recently(Some(&fresh)));
    clock.sleep(1).unwrap();
    assert!(!very_recently(Some(&fresh)));
    // the wider window still holds
    assert_eq!(
        Some(true),
        resolver.is_authenticated_recently(Some(&*fresh))
    );

    let remembered = get_remember_me_token();
    let now = clock.now().get_timestamp();
    proofs(&remembered, &[(authentication_method::UNSPECIFIED, now)]);
    assert!(!very_recently(Some(&remembered)));
}

fn get_username_password_token() -> TokenRef {
    UsernamePasswordToken::new(
        user("wouter", Some("password"), &["ROLE_USER"]),
        "main",
        roles(&["ROLE_USER"]),
    )
    .unwrap()
    .into_ref()
}

#[test]
fn testIsAuthenticatedRecentlyHandlesANullTokenWhateverIsFullFledgedSays() {
    // the default isFullFledged() keeps null out, but nothing guarantees an
    // override does, and reaching getAuthenticationProofs() on null would be
    // fatal
    let resolver = CustomTrustResolver {
        full_fledged: Some(true),
        ..CustomTrustResolver::default()
    };

    assert_eq!(Some(false), resolver.is_authenticated_recently(None));
}

#[test]
fn testRememberMeIsNeverAuthenticatedRecently() {
    let resolver = AuthenticationTrustResolver::default();

    let token = get_remember_me_token();
    let now = php2rs_compatibility_tools::value::clock::time();
    proofs(&token, &[(authentication_method::UNSPECIFIED, now)]);

    assert_eq!(
        Some(false),
        resolver.is_authenticated_recently(Some(&*token))
    );
}

#[test]
fn testisFullFledged() {
    let resolver = AuthenticationTrustResolver::default();

    assert!(!resolver.is_full_fledged(None));
    assert!(!resolver.is_full_fledged(Some(&*get_remember_me_token())));
    assert!(!resolver.is_full_fledged(Some(&*real_custom_remember_me_token())));
    assert!(resolver.is_full_fledged(Some(&*fake())));
}

#[test]
fn testImpersonationKeepsTheTrustOfTheImpersonator() {
    let resolver = AuthenticationTrustResolver::default();
    let switched = |impersonator: TokenRef| {
        SwitchUserToken::new(
            user("bob", Some(""), &["ROLE_USER"]),
            "main",
            roles(&["ROLE_USER"]),
            impersonator,
            None,
        )
        .unwrap()
        .into_ref()
    };

    let token = switched(get_remember_me_token());
    assert!(resolver.is_authenticated(Some(&*token)));
    assert!(resolver.is_remember_me(Some(&*token)));
    assert!(!resolver.is_full_fledged(Some(&*token)));

    let token = switched(user_token("wouter", &["ROLE_USER"]));
    assert!(resolver.is_authenticated(Some(&*token)));
    assert!(!resolver.is_remember_me(Some(&*token)));
    assert!(resolver.is_full_fledged(Some(&*token)));
}

#[test]
fn testIsAuthenticated() {
    let resolver = AuthenticationTrustResolver::default();
    assert!(!resolver.is_authenticated(None));
    assert!(resolver.is_authenticated(Some(&*get_remember_me_token())));
    assert!(resolver.is_authenticated(Some(&*fake())));
}

#[test]
fn testIsRememberMeWithClassAsConstructorButStillExtending() {
    let resolver = AuthenticationTrustResolver::default();

    assert!(!resolver.is_remember_me(None));
    assert!(!resolver.is_remember_me(Some(&*fake())));
    assert!(resolver.is_remember_me(Some(&*get_remember_me_token())));
    assert!(resolver.is_remember_me(Some(&*real_custom_remember_me_token())));
}

#[test]
fn testisFullFledgedWithClassAsConstructorButStillExtending() {
    let resolver = AuthenticationTrustResolver::default();

    assert!(!resolver.is_full_fledged(None));
    assert!(!resolver.is_full_fledged(Some(&*get_remember_me_token())));
    assert!(!resolver.is_full_fledged(Some(&*real_custom_remember_me_token())));
    assert!(resolver.is_full_fledged(Some(&*fake())));
}
