//! Port of Tests/Trigger/JitterTriggerTest.php.
//!
//! Upstream: symfony/scheduler Tests/Trigger/JitterTriggerTest.php

use std::collections::BTreeSet;
use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_scheduler::trigger::{JitterTrigger, PeriodicalTrigger, TriggerInterface};

use crate::support::{StubTrigger, date};

#[test]
fn testCanAddJitter() {
    let time = DateTimeImmutable::now();
    let returned = time.clone();
    let inner = StubTrigger::new(move |_| Ok(Some(returned.clone()))).shared();

    let trigger = JitterTrigger::new(inner, None);

    let values: Vec<i64> = (0..100)
        .map(|_| {
            trigger
                .get_next_run_date(&time)
                .unwrap()
                .map_or(0, |d| d.get_timestamp())
        })
        .collect();

    for value in &values {
        assert!(*value >= time.get_timestamp());
        assert!(*value <= time.get_timestamp() + 60);
    }

    let unique: BTreeSet<i64> = values.into_iter().collect();
    assert!(unique.len() > 1);
}

#[test]
fn testDoesNotSkipRunsWithJitter() {
    let from = date("2026-07-07 16:30:00");
    let inner = PeriodicalTrigger::new(10, Some(from.clone().into()), None).unwrap();
    let trigger = JitterTrigger::new(Arc::new(inner), Some(15));

    // The first run at 16:30:00 was executed at 16:30:12 due to a 12s jitter.
    let run = from.modify("+12 seconds").unwrap();

    let next_run = trigger.get_next_run_date(&run).unwrap();

    let next_run = next_run.expect("a next run");
    // The slot at 16:30:10 is already ran, so the next scheduled run is
    // 16:30:20 + a random jitter up to 15s.
    assert!(next_run.get_timestamp() >= from.modify("+20 seconds").unwrap().get_timestamp());
    assert!(next_run.get_timestamp() <= from.modify("+35 seconds").unwrap().get_timestamp());
}
