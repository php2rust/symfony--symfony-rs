//! Port of Symfony\Component\Security\Core\Authorization\TraceableAccessDecisionManager.php:
//! decorates an access decision manager to log the decisions and the
//! votes of the voters.
//!
//! A nested call (a voter that asks again) gets its own access decision,
//! as with [`AccessDecisionManager`](super::AccessDecisionManager): upstream
//! shares the outer call's decision through a stack. `$voters` is keyed by
//! the voter's [`VoterInterface::name`], for `$voter::class`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/TraceableAccessDecisionManager.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Value;

use super::access_decision::AccessDecision;
use super::access_decision_manager::{AccessDecisionManagerInterface, MultipleAttributes};
use super::voter::voter_interface::VoterInterface;
use crate::authentication::token::TokenRef;
use crate::exception::Error;

/// `TraceableAccessDecisionManager::class`.
pub const TRACEABLE_ACCESS_DECISION_MANAGER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\TraceableAccessDecisionManager";

/// One entry of `$voterDetails`.
#[derive(Clone)]
pub struct VoterDetail {
    /// `'voter'`.
    pub voter: Arc<dyn VoterInterface>,
    /// `'attributes'`.
    pub attributes: Vec<Value>,
    /// `'vote'`.
    pub vote: i32,
    /// `'reasons'`.
    pub reasons: Vec<String>,
}

/// One entry of `getDecisionLog()`.
#[derive(Clone)]
pub struct DecisionLog {
    /// `'attributes'`.
    pub attributes: Vec<Value>,
    /// `'object'`.
    pub object: Value,
    /// `'voterDetails'`.
    pub voter_details: Vec<VoterDetail>,
    /// `'result'`: unset when the decorated manager threw.
    pub result: Option<bool>,
}

#[derive(Default)]
struct State {
    strategy: Option<String>,
    voters: Vec<(String, Arc<dyn VoterInterface>)>,
    decision_log: Vec<DecisionLog>,
    current_log: Vec<DecisionLog>,
}

/// `class TraceableAccessDecisionManager implements
/// AccessDecisionManagerInterface`.
pub struct TraceableAccessDecisionManager {
    manager: Arc<dyn AccessDecisionManagerInterface>,
    state: Mutex<State>,
}

impl TraceableAccessDecisionManager {
    /// `new TraceableAccessDecisionManager($manager)`.
    pub fn new(manager: Arc<dyn AccessDecisionManagerInterface>) -> Self {
        Self {
            manager,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `decide($token, $attributes, $object, $accessDecision,
    /// $allowMultipleAttributes)`.
    ///
    /// # Errors
    ///
    /// What the decorated manager throws.
    pub fn decide_with(
        &self,
        token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        access_decision: Option<&mut AccessDecision>,
        allow_multiple_attributes: MultipleAttributes,
    ) -> Result<bool, Error> {
        // Using a stack since decide can be called by voters
        self.state().current_log.push(DecisionLog {
            attributes: attributes.to_vec(),
            object: object.clone(),
            voter_details: Vec::new(),
            result: None,
        });

        let mut own = AccessDecision::default();
        let access_decision = access_decision.unwrap_or(&mut own);

        let result = self.manager.decide_allowing(
            token,
            attributes,
            object,
            Some(&mut *access_decision),
            allow_multiple_attributes,
        );
        if let Ok(is_granted) = result {
            access_decision.is_granted = is_granted;
        }

        let mut state = self.state();
        state.strategy.clone_from(&access_decision.strategy);
        if let Some(mut current_log) = state.current_log.pop() {
            current_log.result = result.as_ref().ok().copied();
            state.decision_log.push(current_log);
        }

        result
    }

    /// `addVoterVote($voter, $attributes, $vote, $reasons)`.
    pub fn add_voter_vote(
        &self,
        voter: Arc<dyn VoterInterface>,
        attributes: &[Value],
        vote: i32,
        reasons: Vec<String>,
    ) {
        let mut state = self.state();
        // `$this->currentLog[\count($this->currentLog) - 1]` creates the
        // entry `-1` when no decision is being made.
        if let Some(current_log) = state.current_log.last_mut() {
            current_log.voter_details.push(VoterDetail {
                voter: Arc::clone(&voter),
                attributes: attributes.to_vec(),
                vote,
                reasons,
            });
        }
        let name = voter.name();
        match state.voters.iter_mut().find(|(key, _)| *key == name) {
            Some((_, slot)) => *slot = voter,
            None => state.voters.push((name, voter)),
        }
    }

    /// `getStrategy()`.
    pub fn get_strategy(&self) -> String {
        self.state()
            .strategy
            .clone()
            .unwrap_or_else(|| "-".to_owned())
    }

    /// `getVoters()`.
    pub fn get_voters(&self) -> Vec<Arc<dyn VoterInterface>> {
        self.state()
            .voters
            .iter()
            .map(|(_, voter)| Arc::clone(voter))
            .collect()
    }

    /// `getDecisionLog()`.
    pub fn get_decision_log(&self) -> Vec<DecisionLog> {
        self.state().decision_log.clone()
    }

    /// `reset()`.
    pub fn reset(&self) {
        let mut state = self.state();
        state.strategy = None;
        state.voters.clear();
        state.decision_log.clear();
    }
}

impl AccessDecisionManagerInterface for TraceableAccessDecisionManager {
    fn decide(
        &self,
        token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error> {
        self.decide_with(
            token,
            attributes,
            object,
            access_decision,
            MultipleAttributes::Refuse,
        )
    }

    fn decide_allowing(
        &self,
        token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        access_decision: Option<&mut AccessDecision>,
        allow_multiple_attributes: MultipleAttributes,
    ) -> Result<bool, Error> {
        self.decide_with(
            token,
            attributes,
            object,
            access_decision,
            allow_multiple_attributes,
        )
    }
}
