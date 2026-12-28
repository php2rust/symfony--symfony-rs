//! Port of Symfony\Component\Security\Core\Authorization\Voter\TraceableVoter.php:
//! decorates a voter to dispatch the result of each vote.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/Voter/TraceableVoter.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::voter_interface::{CacheableVoterInterface, Vote, VoterInterface};
use crate::authentication::token::TokenRef;
use crate::event::VoteEvent;
use crate::exception::Error;

/// `TraceableVoter::class`.
pub const TRACEABLE_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\TraceableVoter";

/// `class TraceableVoter implements CacheableVoterInterface`.
pub struct TraceableVoter {
    voter: Arc<dyn VoterInterface>,
    event_dispatcher: Arc<dyn EventDispatcherInterface>,
}

impl TraceableVoter {
    /// `new TraceableVoter($voter, $eventDispatcher)`.
    pub fn new(
        voter: Arc<dyn VoterInterface>,
        event_dispatcher: Arc<dyn EventDispatcherInterface>,
    ) -> Self {
        Self {
            voter,
            event_dispatcher,
        }
    }

    /// `getDecoratedVoter()`.
    pub fn get_decorated_voter(&self) -> &Arc<dyn VoterInterface> {
        &self.voter
    }
}

impl VoterInterface for TraceableVoter {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        let mut vote = vote;
        let result = self
            .voter
            .vote(token, subject, attributes, vote.as_deref_mut())?;

        let reasons = vote.map_or_else(Vec::new, |vote| vote.reasons.clone());
        self.event_dispatcher
            .dispatch(
                &mut VoteEvent::new(
                    Arc::clone(&self.voter),
                    subject.clone(),
                    attributes.to_vec(),
                    result,
                    reasons,
                ),
                Some("debug.security.authorization.vote"),
            )
            .map_err(|e| match e.downcast::<Error>() {
                Ok(error) => *error,
                Err(e) => Error::php("Exception", e.to_string()),
            })?;

        Ok(result)
    }

    fn as_cacheable(&self) -> Option<&dyn CacheableVoterInterface> {
        Some(self)
    }

    fn name(&self) -> String {
        TRACEABLE_VOTER.to_owned()
    }

    fn decorated_voter(&self) -> Option<&Arc<dyn VoterInterface>> {
        Some(&self.voter)
    }
}

impl CacheableVoterInterface for TraceableVoter {
    fn supports_attribute(&self, attribute: &str) -> bool {
        self.voter
            .as_cacheable()
            .is_none_or(|voter| voter.supports_attribute(attribute))
    }

    fn supports_type(&self, subject_type: &str) -> bool {
        self.voter
            .as_cacheable()
            .is_none_or(|voter| voter.supports_type(subject_type))
    }
}
