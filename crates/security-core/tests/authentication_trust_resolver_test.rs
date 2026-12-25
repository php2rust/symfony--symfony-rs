//! Port of Tests/Authentication/AuthenticationTrustResolverTest.php.
//!
//! Upstream: symfony/security-core Tests/Authentication/AuthenticationTrustResolverTest.php

use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};
use symfony_security_core::authentication::token::remember_me_token::REMEMBER_ME_TOKEN;
use symfony_security_core::authentication::token::{
    RememberMeToken, SwitchUserToken, TokenInterface, TokenRef,
};
use symfony_security_core::authentication::{
    AuthenticationTrustResolver, AuthenticationTrustResolverInterface,
};
use symfony_security_core::exception::Error;
use symfony_security_core::user::UserRef;

use crate::common::{ConcreteToken, roles, user, user_token};

/// `class FakeCustomToken implements TokenInterface`: its user is a new
/// `InMemoryUser`, its other methods return nothing.
#[derive(Debug)]
struct FakeCustomToken;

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
    let resolver = AuthenticationTrustResolver;

    assert!(!resolver.is_remember_me(None));
    assert!(!resolver.is_remember_me(Some(&*fake())));
    assert!(resolver.is_remember_me(Some(&*real_custom_remember_me_token())));
    assert!(resolver.is_remember_me(Some(&*get_remember_me_token())));
}

#[test]
fn testisFullFledged() {
    let resolver = AuthenticationTrustResolver;

    assert!(!resolver.is_full_fledged(None));
    assert!(!resolver.is_full_fledged(Some(&*get_remember_me_token())));
    assert!(!resolver.is_full_fledged(Some(&*real_custom_remember_me_token())));
    assert!(resolver.is_full_fledged(Some(&*fake())));
}

#[test]
fn testImpersonationKeepsTheTrustOfTheImpersonator() {
    let resolver = AuthenticationTrustResolver;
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
    let resolver = AuthenticationTrustResolver;
    assert!(!resolver.is_authenticated(None));
    assert!(resolver.is_authenticated(Some(&*get_remember_me_token())));
    assert!(resolver.is_authenticated(Some(&*fake())));
}

#[test]
fn testIsRememberMeWithClassAsConstructorButStillExtending() {
    let resolver = AuthenticationTrustResolver;

    assert!(!resolver.is_remember_me(None));
    assert!(!resolver.is_remember_me(Some(&*fake())));
    assert!(resolver.is_remember_me(Some(&*get_remember_me_token())));
    assert!(resolver.is_remember_me(Some(&*real_custom_remember_me_token())));
}

#[test]
fn testisFullFledgedWithClassAsConstructorButStillExtending() {
    let resolver = AuthenticationTrustResolver;

    assert!(!resolver.is_full_fledged(None));
    assert!(!resolver.is_full_fledged(Some(&*get_remember_me_token())));
    assert!(!resolver.is_full_fledged(Some(&*real_custom_remember_me_token())));
    assert!(resolver.is_full_fledged(Some(&*fake())));
}
