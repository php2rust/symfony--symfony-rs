//! Port of Symfony\Component\Security\Core\Authorization\AccessDecisionManager.php
//! and its interface.
//!
//! The access decision of a nested call (a voter that asks again) is its
//! own unless the caller passes one: upstream shares the outer call's
//! decision through a stack.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/AccessDecisionManager.php Authorization/AccessDecisionManagerInterface.php

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::Value;
use symfony_deprecation_contracts::trigger_deprecation;

use super::access_decision::{
    AccessDecision, add_nested_votes, address, is_deciding, pop_decision, push_decision,
    take_nested_votes,
};
use super::strategy::{AccessDecisionStrategyInterface, AffirmativeStrategy};
use super::voter::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, Vote, VoterInterface,
};
use crate::authentication::token::TokenRef;
use crate::exception::{Class, Error};

/// `AccessDecisionManager::class`, as `__METHOD__` names it.
const ACCESS_DECISION_MANAGER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManager";

/// `interface AccessDecisionManagerInterface`.
pub trait AccessDecisionManagerInterface: Send + Sync {
    /// `decide($token, $attributes, $object, $accessDecision)`.
    fn decide(
        &self,
        token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, Error>;

    /// `decide($token, $attributes, $object, $accessDecision,
    /// $allowMultipleAttributes)`: the extra argument `AccessListener`
    /// passes, which a manager that does not read it ignores.
    ///
    /// # Errors
    ///
    /// What [`AccessDecisionManagerInterface::decide`] throws.
    fn decide_allowing(
        &self,
        token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        access_decision: Option<&mut AccessDecision>,
        allow_multiple_attributes: MultipleAttributes,
    ) -> Result<bool, Error> {
        let _ = allow_multiple_attributes;
        self.decide(token, attributes, object, access_decision)
    }
}

/// The `$allowMultipleAttributes` argument of
/// [`AccessDecisionManager::decide_with`], deprecated since Symfony 8.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MultipleAttributes {
    /// More than one attribute is an error (the default).
    #[default]
    Refuse,
    /// More than one attribute is allowed (`AccessListener`).
    Allow,
}

/// What gives the voters of an `iterable` (a container's iterator), at
/// each use.
pub type VoterFactory = dyn Fn() -> Result<Vec<Box<dyn VoterInterface>>, Error> + Send + Sync;

/// The `$voters` of an [`AccessDecisionManager`]: an array, or an
/// iterator iterated at each decision (as PHP's `foreach` does).
pub enum Voters {
    /// An array.
    List(Vec<Box<dyn VoterInterface>>),
    /// An iterator.
    Iterable(Box<VoterFactory>),
}

impl From<Vec<Box<dyn VoterInterface>>> for Voters {
    fn from(voters: Vec<Box<dyn VoterInterface>>) -> Self {
        Self::List(voters)
    }
}

/// `final class AccessDecisionManager`.
pub struct AccessDecisionManager {
    voters: Voters,
    strategy: Box<dyn AccessDecisionStrategyInterface>,
    voters_cache_attributes: Mutex<HashMap<(String, usize), bool>>,
    voters_cache_object: Mutex<HashMap<(String, usize), bool>>,
}

/// Attributes that the voters are asked about together.
struct Request<'a> {
    attributes: &'a [Value],
    /// The names of the attributes: `None` for one that is not a string.
    keys: Vec<Option<String>>,
}

impl<'a> Request<'a> {
    fn new(attributes: &'a [Value]) -> Self {
        let keys = attributes
            .iter()
            .map(|attribute| match attribute {
                Value::String(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        Self { attributes, keys }
    }
}

impl AccessDecisionManager {
    /// `new AccessDecisionManager($voters, $strategy)`.
    pub fn new(
        voters: Vec<Box<dyn VoterInterface>>,
        strategy: Option<Box<dyn AccessDecisionStrategyInterface>>,
    ) -> Self {
        Self::with_voters(Voters::List(voters), strategy)
    }

    /// `new AccessDecisionManager($voters, $strategy)` with `$voters` an
    /// array or an iterator.
    pub fn with_voters(
        voters: Voters,
        strategy: Option<Box<dyn AccessDecisionStrategyInterface>>,
    ) -> Self {
        Self {
            voters,
            strategy: strategy.unwrap_or_else(|| Box::new(AffirmativeStrategy::default())),
            voters_cache_attributes: Mutex::new(HashMap::new()),
            voters_cache_object: Mutex::new(HashMap::new()),
        }
    }

    /// `decide($token, $attributes, $object, $accessDecision,
    /// $allowMultipleAttributes)`.
    pub fn decide_with(
        &self,
        token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        access_decision: Option<&mut AccessDecision>,
        allow_multiple_attributes: MultipleAttributes,
    ) -> Result<bool, Error> {
        // Special case for AccessListener, which passes all attributes of
        // the matched access_control rule at once
        if attributes.len() > 1 {
            if allow_multiple_attributes == MultipleAttributes::Refuse {
                return Err(Error::new(
                    Class::InvalidArgument,
                    format!(
                        "Passing more than one Security attribute to \"{ACCESS_DECISION_MANAGER}::decide()\" is not supported."
                    ),
                ));
            }

            trigger_deprecation(
                b"symfony/security-core",
                b"8.2",
                format!(
                    "Passing more than one Security attribute to \"{ACCESS_DECISION_MANAGER}::decide()\" is deprecated, pass a single attribute instead. For an \"access_control\" rule, move the roles to \"allow_if\" or to the role hierarchy. The \"$allowMultipleAttributes\" argument will be removed in 9.0."
                )
                .as_bytes(),
            );
        }

        // `$accessDecision ??= end($this->accessDecisionStack) ?: new
        // AccessDecision()`: a nested call's votes go to the outer decision
        let nested = access_decision.is_none() && is_deciding();
        let mut own = AccessDecision::default();
        let access_decision = access_decision.unwrap_or(&mut own);
        push_decision(access_decision);
        let decided = self.decide_on(token, attributes, object, access_decision);
        pop_decision();
        if nested {
            add_nested_votes(std::mem::take(&mut own.votes));
        }
        decided
    }

    /// The votes of the voters on `access_decision`.
    fn decide_on(
        &self,
        token: &TokenRef,
        attributes: &[Value],
        object: &Value,
        access_decision: &mut AccessDecision,
    ) -> Result<bool, Error> {
        access_decision.strategy = Some(self.strategy.name());

        // Voters are asked about each attribute separately so that the
        // unanimous strategy denies access if any of them is denied
        let requests = if attributes.len() > 1 && self.strategy.is_unanimous() {
            attributes.chunks(1).map(Request::new).collect()
        } else {
            vec![Request::new(attributes)]
        };
        // use `get_class` to handle anonymous classes
        let key_object = match object {
            Value::Object(object) => object.class().to_owned(),
            other => other.debug_type(),
        };
        let iterated;
        let all_voters = match &self.voters {
            Voters::List(list) => list.as_slice(),
            Voters::Iterable(factory) => {
                iterated = factory()?;
                iterated.as_slice()
            }
        };
        let decision_address = address(access_decision);
        let votes = &mut access_decision.votes;
        let mut results = requests
            .iter()
            .flat_map(|request| all_voters.iter().enumerate().map(move |(key, voter)| (request, key, voter)))
            .filter(|(request, key, voter)| self.supports(*key, &***voter, &request.keys, &key_object))
            .map(|(request, _, voter)| {
            let mut vote = Vote::default();
            let result = voter.vote(token, object, request.attributes, Some(&mut vote))?;

            if ![ACCESS_GRANTED, ACCESS_DENIED, ACCESS_ABSTAIN].contains(&result) {
                return Err(Error::php(
                    "LogicException",
                    format!(
                        "\"{}::vote()\" must return one of \"Symfony\\Component\\Security\\Core\\Authorization\\Voter\\VoterInterface\" constants (\"ACCESS_GRANTED\", \"ACCESS_DENIED\" or \"ACCESS_ABSTAIN\"), \"{result}\" returned.",
                        voter.name()
                    ),
                ));
            }

            vote.voter = voter.name();
            vote.result = result;
            // the votes of the `isGranted()` calls the voter made
            votes.extend(take_nested_votes(decision_address));
            votes.push(vote);

            Ok(result)
        });
        let is_granted = self.strategy.decide(&mut results)?;
        drop(results);
        access_decision.is_granted = is_granted;
        Ok(is_granted)
    }

    /// Whether `getVoters($attributes, $object)` gives the voter `$key`.
    fn supports(
        &self,
        key: usize,
        voter: &dyn VoterInterface,
        key_attributes: &[Option<String>],
        key_object: &str,
    ) -> bool {
        let Some(cacheable) = voter.as_cacheable() else {
            return true;
        };

        let mut supports = true;
        // The voter supports the attributes if it supports at least one attribute of the list
        for key_attribute in key_attributes {
            supports = match key_attribute {
                None => true,
                Some(key_attribute) => *self
                    .voters_cache_attributes
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .entry((key_attribute.clone(), key))
                    .or_insert_with(|| cacheable.supports_attribute(key_attribute)),
            };
            if supports {
                break;
            }
        }
        if !supports {
            return false;
        }

        *self
            .voters_cache_object
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry((key_object.to_owned(), key))
            .or_insert_with(|| cacheable.supports_type(key_object))
    }
}

impl AccessDecisionManagerInterface for AccessDecisionManager {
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
