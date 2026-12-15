//! Port of Symfony\Component\Security\Core\Authorization\AccessDecision.php.
//!
//! PHP's `AuthorizationChecker` and `AccessDecisionManager` keep a stack
//! of the decisions being made (`$accessDecisionStack`); here it is one
//! stack per thread. A nested `isGranted()` or `decide()` call (an expression's
//! `is_granted()`, an `IsGrantedContext`) without its own decision adds
//! its votes to the decision of the call around it, in the order they
//! are cast. Here a nested call decides on a decision of its own and
//! hands its votes to the stack ([`add_nested_votes`]); the access
//! decision manager adds them to the outer decision before the vote of
//! the voter that made the nested call ([`take_nested_votes`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/AccessDecision.php

use std::cell::RefCell;

use super::voter::voter_interface::{ACCESS_DENIED, ACCESS_GRANTED, Vote};

thread_local! {
    /// The decisions authorization checkers are making on this thread
    /// (by address), with the votes of nested calls waiting to be added.
    static DECISION_STACK: RefCell<Vec<(usize, Vec<Vote>)>> = const { RefCell::new(Vec::new()) };
}

/// The address that identifies a decision on the stack.
pub(crate) fn address(access_decision: &AccessDecision) -> usize {
    std::ptr::from_ref(access_decision).addr()
}

/// Whether an authorization checker is making a decision on this thread
/// (`end($this->accessDecisionStack)` is not `false`).
pub(crate) fn is_deciding() -> bool {
    DECISION_STACK.with_borrow(|stack| !stack.is_empty())
}

/// `$this->accessDecisionStack[] = $accessDecision`.
pub(crate) fn push_decision(access_decision: &AccessDecision) {
    DECISION_STACK.with_borrow_mut(|stack| stack.push((address(access_decision), Vec::new())));
}

/// `array_pop($this->accessDecisionStack)`.
pub(crate) fn pop_decision() {
    DECISION_STACK.with_borrow_mut(|stack| {
        stack.pop();
    });
}

/// Gives the votes of a nested decision to the decision being made.
pub(crate) fn add_nested_votes(votes: Vec<Vote>) {
    DECISION_STACK.with_borrow_mut(|stack| {
        if let Some((_, nested)) = stack.last_mut() {
            nested.extend(votes);
        }
    });
}

/// The votes nested calls gave the decision at `address` since the last
/// call.
pub(crate) fn take_nested_votes(address: usize) -> Vec<Vote> {
    DECISION_STACK.with_borrow_mut(|stack| {
        stack
            .iter_mut()
            .rev()
            .find(|(decision, _)| *decision == address)
            .map_or_else(Vec::new, |(_, nested)| std::mem::take(nested))
    })
}

/// `class AccessDecision`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AccessDecision {
    /// `$strategy`.
    pub strategy: Option<String>,
    /// `$isGranted`.
    pub is_granted: bool,
    /// `$votes`.
    pub votes: Vec<Vote>,
}

impl AccessDecision {
    /// `getMessage()`.
    pub fn get_message(&self) -> String {
        let mut message = if self.is_granted {
            "Access Granted."
        } else {
            "Access Denied."
        }
        .to_owned();
        let access = if self.is_granted {
            ACCESS_GRANTED
        } else {
            ACCESS_DENIED
        };

        for vote in &self.votes {
            if vote.result != access {
                continue;
            }
            for reason in &vote.reasons {
                message.push(' ');
                message.push_str(reason);
            }
        }

        message
    }
}
