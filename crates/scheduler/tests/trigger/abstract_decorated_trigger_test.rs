//! Port of Tests/Trigger/AbstractDecoratedTriggerTest.php.
//!
//! Upstream: symfony/scheduler Tests/Trigger/AbstractDecoratedTriggerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_scheduler::trigger::abstract_decorated_trigger::{decorators, inner};
use php2rs_rustfony_scheduler::trigger::{
    ExcludeTimeTrigger, JitterTrigger, Trigger, same_trigger,
};

use crate::support::StubTrigger;

#[test]
fn testCanGetInnerTrigger() {
    let inner_trigger = StubTrigger::null().shared();
    let trigger: Trigger = Arc::new(JitterTrigger::new(Arc::clone(&inner_trigger), None));

    assert!(same_trigger(&inner_trigger, &inner(&trigger)));
    let all = decorators(&trigger);
    assert_eq!(all.len(), 1);
    assert!(same_trigger(&trigger, &all[0]));
}

#[test]
fn testCanGetNestedInnerTrigger() {
    let inner_trigger = StubTrigger::null().shared();
    let jitter: Trigger = Arc::new(JitterTrigger::new(Arc::clone(&inner_trigger), None));
    let trigger: Trigger = Arc::new(ExcludeTimeTrigger::new(
        Arc::clone(&jitter),
        DateTimeImmutable::now(),
        DateTimeImmutable::now(),
    ));

    assert!(same_trigger(&inner_trigger, &inner(&trigger)));
    let all = decorators(&trigger);
    assert_eq!(all.len(), 2);
    assert!(same_trigger(&trigger, &all[0]));
    assert!(same_trigger(&jitter, &all[1]));
}
