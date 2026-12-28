//! Port of Tests/Trigger/SerializedTriggerTest.php.
//!
//! Upstream: symfony/scheduler Tests/Trigger/SerializedTriggerTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_scheduler::exception::Class;
use php2rs_rustfony_scheduler::trigger::{SerializedTrigger, TriggerInterface};

#[test]
fn testToString() {
    assert_eq!(
        "every 5 seconds",
        SerializedTrigger::new("every 5 seconds").to_php_string()
    );
}

#[test]
fn testGetNextRunDate() {
    let error = SerializedTrigger::new("every 5 seconds")
        .get_next_run_date(&DateTimeImmutable::now())
        .unwrap_err();

    assert_eq!(&Class::Logic, error.class());
    assert_eq!(
        "Not possible to get next run date from a deserialized trigger.",
        error.message()
    );
}
