//! Port of Symfony\Component\Security\Core\Authorization\Voter\VoterInterface.php,
//! `CacheableVoterInterface` and `Vote`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/Voter/VoterInterface.php Authorization/Voter/CacheableVoterInterface.php Authorization/Voter/Vote.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::authentication::token::TokenRef;
use crate::exception::Error;

/// `VoterInterface::ACCESS_GRANTED`.
pub const ACCESS_GRANTED: i32 = 1;
/// `VoterInterface::ACCESS_ABSTAIN`.
pub const ACCESS_ABSTAIN: i32 = 0;
/// `VoterInterface::ACCESS_DENIED`.
pub const ACCESS_DENIED: i32 = -1;

/// `class Vote`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Vote {
    /// `$voter`: the voter's class, or its string form.
    pub voter: String,
    /// `$result`: one of the `ACCESS_*` constants.
    pub result: i32,
    /// `$reasons`.
    pub reasons: Vec<String>,
    /// `$extraData`.
    pub extra_data: PhpArray,
    /// `$nestedVotes`: the votes cast on the checks that the voted
    /// expression or closure made.
    pub nested_votes: Vec<Self>,
    re_authentication_attribute: Option<String>,
}

impl Vote {
    /// `addReason($reason)`.
    pub fn add_reason(&mut self, reason: impl Into<String>) {
        self.reasons.push(reason.into());
    }

    /// `$reAuthenticationAttribute`: the denied attribute a fresh
    /// authentication could grant, see
    /// [`Vote::request_re_authentication`].
    pub fn re_authentication_attribute(&self) -> Option<&str> {
        self.re_authentication_attribute.as_deref()
    }

    /// `requestReAuthentication($attribute)`: tells the firewall that a
    /// fresh authentication could grant the attribute this vote denies, or
    /// one that an expression or a closure it evaluated was denied. The
    /// firewall then starts a re-authentication instead of a 403 answer.
    pub fn request_re_authentication(&mut self, attribute: impl Into<String>) {
        self.re_authentication_attribute = Some(attribute.into());
    }
}

/// `$vote?->addReason($reason)`.
pub fn add_reason(vote: &mut Option<&mut Vote>, reason: impl Into<String>) {
    if let Some(vote) = vote {
        vote.add_reason(reason);
    }
}

/// `interface VoterInterface`.
pub trait VoterInterface: Send + Sync {
    /// `vote($token, $subject, $attributes, $vote)`: one of the
    /// `ACCESS_*` constants.
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        vote: Option<&mut Vote>,
    ) -> Result<i32, Error>;

    /// The voter as a `CacheableVoterInterface`, when its class implements
    /// it.
    fn as_cacheable(&self) -> Option<&dyn CacheableVoterInterface> {
        None
    }

    /// `$voter instanceof \Stringable ? (string) $voter :
    /// get_debug_type($voter)`, for `Vote::$voter`.
    fn name(&self) -> String;

    /// `$voter->getDecoratedVoter()` when the voter is a `TraceableVoter`.
    fn decorated_voter(&self) -> Option<&Arc<dyn VoterInterface>> {
        None
    }
}

/// `interface CacheableVoterInterface extends VoterInterface`.
pub trait CacheableVoterInterface {
    /// `supportsAttribute($attribute)`.
    fn supports_attribute(&self, attribute: &str) -> bool;

    /// `supportsType($subjectType)`.
    fn supports_type(&self, subject_type: &str) -> bool;
}
