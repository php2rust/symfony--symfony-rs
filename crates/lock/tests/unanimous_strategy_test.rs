//! Upstream: symfony/lock Tests/Strategy/UnanimousStrategyTest.php

use php2rs_rustfony_lock::strategy::{StrategyInterface, UnanimousStrategy};

/// `provideMetResults`: success, failure, total, isMet.
const MET_RESULTS: [(i64, i64, i64, bool); 16] = [
    (3, 0, 3, true),
    (2, 1, 3, false),
    (2, 0, 3, false),
    (1, 2, 3, false),
    (1, 1, 3, false),
    (1, 0, 3, false),
    (0, 3, 3, false),
    (0, 2, 3, false),
    (0, 1, 3, false),
    (0, 0, 3, false),
    (2, 0, 2, true),
    (1, 1, 2, false),
    (1, 0, 2, false),
    (0, 2, 2, false),
    (0, 1, 2, false),
    (0, 0, 2, false),
];

/// `provideIndeterminate`: success, failure, total, canBeMet.
const INDETERMINATE: [(i64, i64, i64, bool); 16] = [
    (3, 0, 3, true),
    (2, 1, 3, false),
    (2, 0, 3, true),
    (1, 2, 3, false),
    (1, 1, 3, false),
    (1, 0, 3, true),
    (0, 3, 3, false),
    (0, 2, 3, false),
    (0, 1, 3, false),
    (0, 0, 3, true),
    (2, 0, 2, true),
    (1, 1, 2, false),
    (1, 0, 2, true),
    (0, 2, 2, false),
    (0, 1, 2, false),
    (0, 0, 2, true),
];

#[test]
fn testMet() {
    let strategy = UnanimousStrategy;
    for (success, _failure, total, is_met) in MET_RESULTS {
        assert_eq!(
            is_met,
            strategy.is_met(success, total),
            "{success}, {total}"
        );
    }
}

#[test]
fn testCanBeMet() {
    let strategy = UnanimousStrategy;
    for (_success, failure, total, can_be_met) in INDETERMINATE {
        assert_eq!(
            can_be_met,
            strategy.can_be_met(failure, total),
            "{failure}, {total}"
        );
    }
}
