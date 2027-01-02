//! An application's own trust resolver, written as a PHP class: an object
//! of a class that implements `AuthenticationTrustResolverInterface`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value};

use super::authentication_trust_resolver::{
    AUTHENTICATION_TRUST_RESOLVER_INTERFACE, AuthenticationTrustResolverInterface,
};
use super::token::TokenRef;
use super::token::token_interface::token_value;

/// An object that implements `AuthenticationTrustResolverInterface`, as a
/// trust resolver. An error that one of its methods throws is a "no", so
/// that no such token is trusted.
#[derive(Debug)]
pub struct TrustResolverObject(Object);

impl TrustResolverObject {
    /// The trust resolver that `value` holds, when its class implements the
    /// interface.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        object
            .instance_of(AUTHENTICATION_TRUST_RESOLVER_INTERFACE)
            .then(|| Self(Arc::clone(object)))
    }

    /// What the method says, or `None` when the class does not have it.
    fn ask(&self, method: &str, token: Option<&TokenRef>) -> Option<bool> {
        let token = token.map_or(Value::Null, token_value);
        let answer = self.0.call_method(method, &[token])?;
        Some(answer.is_ok_and(|answer| answer.is_truthy()))
    }
}

impl AuthenticationTrustResolverInterface for TrustResolverObject {
    fn is_authenticated(&self, token: Option<&TokenRef>) -> bool {
        self.ask("isAuthenticated", token).unwrap_or_default()
    }

    fn is_remember_me(&self, token: Option<&TokenRef>) -> bool {
        self.ask("isRememberMe", token).unwrap_or_default()
    }

    fn is_full_fledged(&self, token: Option<&TokenRef>) -> bool {
        self.ask("isFullFledged", token).unwrap_or_default()
    }

    fn is_authenticated_recently(&self, token: Option<&TokenRef>) -> Option<bool> {
        self.ask("isAuthenticatedRecently", token)
    }

    fn is_authenticated_very_recently(&self, token: Option<&TokenRef>) -> Option<bool> {
        self.ask("isAuthenticatedVeryRecently", token)
    }

    fn debug_type(&self) -> &str {
        self.0.class()
    }
}
