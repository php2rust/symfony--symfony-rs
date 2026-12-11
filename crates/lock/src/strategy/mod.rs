//! The quorum strategies of `CombinedStore`.
//!
//! Upstream: symfony/lock Strategy/StrategyInterface.php Strategy/ConsensusStrategy.php Strategy/UnanimousStrategy.php

use std::fmt;

/// `StrategyInterface`.
pub trait StrategyInterface: Send + Sync + fmt::Debug {
    /// `isMet($numberOfSuccess, $numberOfItems)`.
    fn is_met(&self, number_of_success: i64, number_of_items: i64) -> bool;

    /// `canBeMet($numberOfFailure, $numberOfItems)`: whether the quorum
    /// can still be met after `number_of_failure` failures.
    fn can_be_met(&self, number_of_failure: i64, number_of_items: i64) -> bool;
}

/// `ConsensusStrategy`: more than half of the items.
#[derive(Clone, Copy, Debug, Default)]
pub struct ConsensusStrategy;

impl StrategyInterface for ConsensusStrategy {
    fn is_met(&self, number_of_success: i64, number_of_items: i64) -> bool {
        // `$numberOfSuccess > ($numberOfItems / 2)` in whole numbers.
        number_of_success * 2 > number_of_items
    }

    fn can_be_met(&self, number_of_failure: i64, number_of_items: i64) -> bool {
        number_of_failure * 2 < number_of_items
    }
}

/// `UnanimousStrategy`: every item.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnanimousStrategy;

impl StrategyInterface for UnanimousStrategy {
    fn is_met(&self, number_of_success: i64, number_of_items: i64) -> bool {
        number_of_success == number_of_items
    }

    fn can_be_met(&self, number_of_failure: i64, _number_of_items: i64) -> bool {
        number_of_failure == 0
    }
}
