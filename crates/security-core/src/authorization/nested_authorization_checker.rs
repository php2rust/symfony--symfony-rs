//! Port of Symfony\Component\Security\Core\Authorization\NestedAuthorizationChecker.php:
//! decides each check that an expression or a closure makes in a decision
//! of its own. The voter of the expression or the closure then knows which
//! checks a re-authentication could grant, and reports the reasons they
//! gave.
//!
//! PHP gives the votes of each check to the vote of the voter at once. Here
//! the voter takes them from the checker when the expression or the closure
//! is done ([`NestedAuthorizationChecker::report`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/NestedAuthorizationChecker.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Value;

use super::access_decision::AccessDecision;
use super::authorization_checker::{
    AuthorizationCheckerInterface, GuestAuthorizationCheckerInterface,
    UserAuthorizationCheckerInterface,
};
use super::token_authorization_checker::guest_checker;
use super::voter::voter_interface::{ACCESS_DENIED, ACCESS_GRANTED, Vote};
use crate::exception::Error;
use crate::user::UserRef;

/// `NestedAuthorizationChecker::class`.
pub(crate) const NESTED_AUTHORIZATION_CHECKER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\NestedAuthorizationChecker";

/// What the checks of an expression or a closure gave.
#[derive(Default)]
struct State {
    re_authentication_attribute: Option<String>,
    votes: Vec<Vote>,
}

/// `final class NestedAuthorizationChecker implements
/// AuthorizationCheckerInterface, GuestAuthorizationCheckerInterface`.
pub(crate) struct NestedAuthorizationChecker {
    authorization_checker: Arc<dyn AuthorizationCheckerInterface>,
    state: Mutex<State>,
}

impl NestedAuthorizationChecker {
    /// `new NestedAuthorizationChecker($authorizationChecker, $vote)`.
    pub fn new(authorization_checker: Arc<dyn AuthorizationCheckerInterface>) -> Self {
        Self {
            authorization_checker,
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$reAuthenticationAttribute`: the first checked attribute whose
    /// denial requested a re-authentication.
    pub fn re_authentication_attribute(&self) -> Option<String> {
        self.state().re_authentication_attribute.clone()
    }

    /// Gives the votes of the checks to `$vote->nestedVotes`, then
    /// `addReasons($vote, $isGranted)`: the reasons the checks gave for the
    /// same outcome. An expression or a closure that threw has no outcome.
    pub fn report(&self, vote: &mut Vote, is_granted: Option<bool>) {
        let votes = std::mem::take(&mut self.state().votes);
        if let Some(is_granted) = is_granted {
            let result = if is_granted {
                ACCESS_GRANTED
            } else {
                ACCESS_DENIED
            };
            for reason in votes
                .iter()
                .filter(|check| check.result == result)
                .flat_map(|check| &check.reasons)
            {
                vote.add_reason(reason.clone());
            }
        }
        vote.nested_votes.extend(votes);
    }
}

impl AuthorizationCheckerInterface for NestedAuthorizationChecker {
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        if access_decision.is_some() {
            return self
                .authorization_checker
                .is_granted(attribute, subject, access_decision);
        }

        let mut access_decision = AccessDecision::default();
        let is_granted = self.authorization_checker.is_granted(
            attribute,
            subject,
            Some(&mut access_decision),
        )?;

        let mut state = self.state();
        // like the firewall does, only the voter of the checked attribute
        // can request a re-authentication for it
        if !is_granted
            && state.re_authentication_attribute.is_none()
            && let Value::String(name) = attribute
            && access_decision.votes.iter().any(|vote| {
                vote.result == ACCESS_DENIED
                    && vote
                        .re_authentication_attribute()
                        .is_some_and(|requested| requested.as_bytes() == name.as_bytes())
            })
        {
            state.re_authentication_attribute = Some(name.to_string_lossy().into_owned());
        }
        state.votes.extend(access_decision.votes);

        Ok(is_granted)
    }

    fn as_user_checker(&self) -> Option<&dyn UserAuthorizationCheckerInterface> {
        Some(self)
    }

    fn as_guest_checker(&self) -> Option<&dyn GuestAuthorizationCheckerInterface> {
        Some(self)
    }

    fn debug_type(&self) -> &'static str {
        NESTED_AUTHORIZATION_CHECKER
    }
}

impl UserAuthorizationCheckerInterface for NestedAuthorizationChecker {
    fn is_granted_for_user(
        &self,
        user: &UserRef,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.is_granted_for_user_or_guest(Some(user), attribute, subject, access_decision)
    }
}

impl GuestAuthorizationCheckerInterface for NestedAuthorizationChecker {
    fn is_granted_for_user_or_guest(
        &self,
        user: Option<&UserRef>,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        guest_checker(&*self.authorization_checker)?.is_granted_for_user_or_guest(
            user,
            attribute,
            subject,
            access_decision,
        )
    }
}
