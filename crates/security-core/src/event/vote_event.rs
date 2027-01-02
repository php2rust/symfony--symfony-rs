//! Port of Symfony\Component\Security\Core\Event\VoteEvent.php: the vote
//! of a voter, which `TraceableVoter` dispatches.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Event/VoteEvent.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::authorization::voter::voter_interface::VoterInterface;

/// `final class VoteEvent extends Event`.
#[derive(Clone)]
pub struct VoteEvent {
    parent: Event,
    voter: Arc<dyn VoterInterface>,
    subject: Value,
    attributes: Vec<Value>,
    vote: i32,
    reasons: Vec<String>,
}

impl VoteEvent {
    /// `VoteEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Security\\Core\\Event\\VoteEvent";

    /// `new VoteEvent($voter, $subject, $attributes, $vote, $reasons)`.
    pub fn new(
        voter: Arc<dyn VoterInterface>,
        subject: Value,
        attributes: Vec<Value>,
        vote: i32,
        reasons: Vec<String>,
    ) -> Self {
        Self {
            parent: Event::new(),
            voter,
            subject,
            attributes,
            vote,
            reasons,
        }
    }

    /// `getVoter()`.
    pub fn get_voter(&self) -> &Arc<dyn VoterInterface> {
        &self.voter
    }

    /// `getSubject()`.
    pub fn get_subject(&self) -> &Value {
        &self.subject
    }

    /// `getAttributes()`.
    pub fn get_attributes(&self) -> &[Value] {
        &self.attributes
    }

    /// `getVote()`.
    pub fn get_vote(&self) -> i32 {
        self.vote
    }

    /// `getReasons()`.
    pub fn get_reasons(&self) -> &[String] {
        &self.reasons
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.parent.stop_propagation();
    }
}

impl EventObject for VoteEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.parent.is_propagation_stopped()
    }
}
