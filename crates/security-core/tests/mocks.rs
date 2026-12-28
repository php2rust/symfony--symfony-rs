//! Mocks of the interfaces the tests ask PHPUnit's `createMock()` for.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_security_core::authentication::token::{TokenInterface, TokenRef};
use php2rs_rustfony_security_core::authentication::{
    AuthenticationTrustResolver, AuthenticationTrustResolverInterface,
};
use php2rs_rustfony_security_core::authorization::voter::voter_interface::{
    CacheableVoterInterface, Vote, VoterInterface,
};
use php2rs_rustfony_security_core::authorization::{
    AccessDecision, AccessDecisionManagerInterface,
};
use php2rs_rustfony_security_core::exception::Error;

/// A call a mock recorded.
#[derive(Debug, Clone)]
pub struct Call {
    /// The token (for `vote()` and `decide()`).
    pub token: Option<TokenRef>,
    /// The subject.
    pub subject: Value,
    /// The attributes.
    pub attributes: Vec<Value>,
}

/// `createMock(VoterInterface::class)` or
/// `createMock(CacheableVoterInterface::class)`.
#[derive(Default)]
pub struct MockVoter {
    /// `vote()` returns this.
    pub vote: i32,
    /// `Some` for a `CacheableVoterInterface`: what `supportsAttribute()`
    /// returns for each attribute (the last answer for later ones).
    pub supports_attribute: Option<Vec<bool>>,
    /// What `supportsType()` returns.
    pub supports_type: bool,
    /// The `vote()` calls.
    pub votes: Arc<Mutex<Vec<Call>>>,
    /// The `supportsAttribute()` calls.
    pub attribute_calls: Arc<Mutex<Vec<String>>>,
    /// The `supportsType()` calls.
    pub type_calls: Arc<Mutex<Vec<String>>>,
}

impl MockVoter {
    /// A `VoterInterface` mock whose `vote()` returns `vote`.
    pub fn voting(vote: i32) -> Self {
        Self {
            vote,
            ..Self::default()
        }
    }

    /// A `CacheableVoterInterface` mock.
    pub fn cacheable(vote: i32, supports_attribute: Vec<bool>, supports_type: bool) -> Self {
        Self {
            vote,
            supports_attribute: Some(supports_attribute),
            supports_type,
            ..Self::default()
        }
    }
}

impl VoterInterface for MockVoter {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        _vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        self.votes.lock().unwrap().push(Call {
            token: Some(Arc::clone(token)),
            subject: subject.clone(),
            attributes: attributes.to_vec(),
        });
        Ok(self.vote)
    }

    fn as_cacheable(&self) -> Option<&dyn CacheableVoterInterface> {
        self.supports_attribute
            .as_ref()
            .map(|_| self as &dyn CacheableVoterInterface)
    }

    fn name(&self) -> String {
        "MockObject_VoterInterface".to_owned()
    }
}

impl CacheableVoterInterface for MockVoter {
    fn supports_attribute(&self, attribute: &str) -> bool {
        let mut calls = self.attribute_calls.lock().unwrap();
        let answers = self.supports_attribute.as_deref().unwrap_or_default();
        let answer = answers
            .get(calls.len())
            .or_else(|| answers.last())
            .copied()
            .unwrap_or(true);
        calls.push(attribute.to_owned());
        answer
    }

    fn supports_type(&self, subject_type: &str) -> bool {
        self.type_calls
            .lock()
            .unwrap()
            .push(subject_type.to_owned());
        self.supports_type
    }
}

/// `createMock(AccessDecisionManagerInterface::class)`: `decide()`
/// returns `decide`.
#[derive(Default)]
pub struct MockAccessDecisionManager {
    /// What `decide()` returns.
    pub decide: bool,
    /// The `decide()` calls.
    pub calls: Arc<Mutex<Vec<Call>>>,
}

impl AccessDecisionManagerInterface for MockAccessDecisionManager {
    fn decide(
        &self,
        token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        _access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.calls.lock().unwrap().push(Call {
            token: Some(Arc::clone(token)),
            subject: object.clone(),
            attributes: attributes.to_vec(),
        });
        Ok(self.decide)
    }
}

/// The subclasses of `AuthenticationTrustResolver` and the legacy
/// implementations of its interface that the tests declare.
#[derive(Clone, Default)]
pub struct CustomTrustResolver {
    /// The parent class.
    pub parent: AuthenticationTrustResolver,
    /// The resolver has no parent class: it only has the methods that the
    /// other fields give.
    pub legacy: bool,
    /// What `isFullFledged()` returns, when it is overridden.
    pub full_fledged: Option<bool>,
    /// What `isAuthenticatedRecently()` returns, when it is overridden.
    pub recently: Arc<Mutex<Option<bool>>>,
    /// What `isAuthenticatedVeryRecently()` returns, when it is overridden.
    pub very_recently: Arc<Mutex<Option<bool>>>,
}

impl AuthenticationTrustResolverInterface for CustomTrustResolver {
    fn is_authenticated(&self, token: Option<&dyn TokenInterface>) -> bool {
        self.parent.is_authenticated(token)
    }

    fn is_remember_me(&self, token: Option<&dyn TokenInterface>) -> bool {
        !self.legacy && self.parent.is_remember_me(token)
    }

    fn is_full_fledged(&self, token: Option<&dyn TokenInterface>) -> bool {
        self.full_fledged.unwrap_or_else(|| {
            if self.legacy {
                self.is_authenticated(token)
            } else {
                self.parent.is_full_fledged(token)
            }
        })
    }

    fn is_authenticated_recently(&self, token: Option<&dyn TokenInterface>) -> Option<bool> {
        let overridden = *self.recently.lock().unwrap();
        if overridden.is_some() || self.legacy {
            return overridden;
        }
        Some(
            self.parent
                .is_authenticated_within(token, self.is_full_fledged(token), 7200),
        )
    }

    fn is_authenticated_very_recently(&self, token: Option<&dyn TokenInterface>) -> Option<bool> {
        let overridden = *self.very_recently.lock().unwrap();
        if overridden.is_some() || self.legacy {
            return overridden;
        }
        Some(
            self.parent
                .is_authenticated_within(token, self.is_full_fledged(token), 300),
        )
    }

    fn debug_type(&self) -> &'static str {
        "AuthenticationTrustResolverInterface@anonymous"
    }
}
