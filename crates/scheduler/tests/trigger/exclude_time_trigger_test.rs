//! Port of Tests/Trigger/ExcludeTimeTriggerTest.php.
//!
//! Upstream: symfony/scheduler Tests/Trigger/ExcludeTimeTriggerTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_scheduler::trigger::{ExcludeTimeTrigger, TriggerInterface};

use crate::support::{StubTrigger, date};

#[test]
fn testGetNextRun() {
    let inner =
        StubTrigger::new(|d: &DateTimeImmutable| Ok(Some(d.modify("+1 sec").unwrap()))).shared();

    let scheduled = ExcludeTimeTrigger::new(
        inner,
        date("2020-02-20T02:02:02Z"),
        date("2020-02-20T20:20:20Z"),
    );

    let next = |run: &str| scheduled.get_next_run_date(&date(run)).unwrap().unwrap();
    assert_eq!(date("2020-02-20T02:02:01Z"), next("2020-02-20T02:02:00Z"));
    assert_eq!(date("2020-02-20T20:20:21Z"), next("2020-02-20T02:02:02Z"));
    assert_eq!(date("2020-02-20T20:20:21Z"), next("2020-02-20T20:20:20Z"));
    assert_eq!(date("2020-02-20T22:22:23Z"), next("2020-02-20T22:22:22Z"));
}
