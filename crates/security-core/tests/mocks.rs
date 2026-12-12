//! Mocks of the interfaces the tests ask PHPUnit's `createMock()` for.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php_value::Value;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authorization::voter::voter_interface::{
    CacheableVoterInterface, Vote, VoterInterface,
};
use symfony_security_core::authorization::{AccessDecision, AccessDecisionManagerInterface};
use symfony_security_core::exception::Error;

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
