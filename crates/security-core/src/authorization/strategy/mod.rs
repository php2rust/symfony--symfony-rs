//! Port of Symfony\Component\Security\Core\Authorization\Strategy: how
//! the access decision manager turns votes into a decision.
//!
//! A strategy reads the votes one by one: the voters after the one that
//! decides are not asked, as upstream's generator gives them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/Strategy/AccessDecisionStrategyInterface.php Authorization/Strategy/AffirmativeStrategy.php Authorization/Strategy/ConsensusStrategy.php Authorization/Strategy/PriorityStrategy.php Authorization/Strategy/UnanimousStrategy.php

use crate::authorization::voter::voter_interface::{ACCESS_DENIED, ACCESS_GRANTED};
use crate::exception::Error;

/// The votes, as the manager collects them.
pub type Results<'a> = dyn Iterator<Item = Result<i32, Error>> + 'a;

/// `interface AccessDecisionStrategyInterface`.
pub trait AccessDecisionStrategyInterface: Send + Sync {
    /// `decide($results)`.
    fn decide(&self, results: &mut Results<'_>) -> Result<bool, Error>;

    /// `(string) $strategy` for a `\Stringable` strategy, else
    /// `get_debug_type($strategy)`.
    fn name(&self) -> String;

    /// `$strategy instanceof UnanimousStrategy`: whether the manager asks
    /// the voters about each attribute separately.
    fn is_unanimous(&self) -> bool {
        false
    }
}

/// Whether a strategy grants access when every voter abstained
/// (`$allowIfAllAbstainDecisions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AllAbstain {
    /// Deny access (the default).
    #[default]
    Deny,
    /// Grant access.
    Allow,
}

impl AllAbstain {
    const fn allows(self) -> bool {
        matches!(self, Self::Allow)
    }
}

/// `final class AffirmativeStrategy`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AffirmativeStrategy {
    all_abstain: AllAbstain,
}

impl AffirmativeStrategy {
    /// `new AffirmativeStrategy($allowIfAllAbstainDecisions)`.
    pub const fn new(all_abstain: AllAbstain) -> Self {
        Self { all_abstain }
    }
}

impl AccessDecisionStrategyInterface for AffirmativeStrategy {
    fn decide(&self, results: &mut Results<'_>) -> Result<bool, Error> {
        let mut deny = 0;
        for result in results {
            let result = result?;
            if result == ACCESS_GRANTED {
                return Ok(true);
            }

            if result == ACCESS_DENIED {
                deny += 1;
            }
        }

        if deny > 0 {
            return Ok(false);
        }

        Ok(self.all_abstain.allows())
    }

    fn name(&self) -> String {
        "affirmative".to_owned()
    }
}

/// `final class ConsensusStrategy`.
#[derive(Debug, Clone, Copy)]
pub struct ConsensusStrategy {
    all_abstain: AllAbstain,
    /// `$allowIfEqualGrantedDeniedDecisions`.
    allow_if_equal: bool,
}

impl Default for ConsensusStrategy {
    fn default() -> Self {
        Self::new(AllAbstain::Deny, true)
    }
}

impl ConsensusStrategy {
    /// `new ConsensusStrategy($allowIfAllAbstainDecisions,
    /// $allowIfEqualGrantedDeniedDecisions)`.
    pub const fn new(all_abstain: AllAbstain, allow_if_equal_granted_denied: bool) -> Self {
        Self {
            all_abstain,
            allow_if_equal: allow_if_equal_granted_denied,
        }
    }
}

impl AccessDecisionStrategyInterface for ConsensusStrategy {
    fn decide(&self, results: &mut Results<'_>) -> Result<bool, Error> {
        let mut grant = 0;
        let mut deny = 0;
        for result in results {
            let result = result?;
            if result == ACCESS_GRANTED {
                grant += 1;
            } else if result == ACCESS_DENIED {
                deny += 1;
            }
        }

        if grant > deny {
            return Ok(true);
        }

        if deny > grant {
            return Ok(false);
        }

        if grant > 0 {
            return Ok(self.allow_if_equal);
        }

        Ok(self.all_abstain.allows())
    }

    fn name(&self) -> String {
        "consensus".to_owned()
    }
}

/// `final class PriorityStrategy`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PriorityStrategy {
    all_abstain: AllAbstain,
}

impl PriorityStrategy {
    /// `new PriorityStrategy($allowIfAllAbstainDecisions)`.
    pub const fn new(all_abstain: AllAbstain) -> Self {
        Self { all_abstain }
    }
}

impl AccessDecisionStrategyInterface for PriorityStrategy {
    fn decide(&self, results: &mut Results<'_>) -> Result<bool, Error> {
        for result in results {
            let result = result?;
            if result == ACCESS_GRANTED {
                return Ok(true);
            }

            if result == ACCESS_DENIED {
                return Ok(false);
            }
        }

        Ok(self.all_abstain.allows())
    }

    fn name(&self) -> String {
        "priority".to_owned()
    }
}

/// `final class UnanimousStrategy`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnanimousStrategy {
    all_abstain: AllAbstain,
}

impl UnanimousStrategy {
    /// `new UnanimousStrategy($allowIfAllAbstainDecisions)`.
    pub const fn new(all_abstain: AllAbstain) -> Self {
        Self { all_abstain }
    }
}

impl AccessDecisionStrategyInterface for UnanimousStrategy {
    fn decide(&self, results: &mut Results<'_>) -> Result<bool, Error> {
        let mut grant = 0;
        for result in results {
            let result = result?;
            if result == ACCESS_DENIED {
                return Ok(false);
            }

            if result == ACCESS_GRANTED {
                grant += 1;
            }
        }

        // no deny votes
        if grant > 0 {
            return Ok(true);
        }

        Ok(self.all_abstain.allows())
    }

    fn name(&self) -> String {
        "unanimous".to_owned()
    }

    fn is_unanimous(&self) -> bool {
        true
    }
}
