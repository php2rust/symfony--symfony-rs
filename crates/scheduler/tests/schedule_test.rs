//! Port of Tests/ScheduleTest.php.
//!
//! Upstream: symfony/scheduler Tests/ScheduleTest.php

use symfony_scheduler::exception::Class;
use symfony_scheduler::{RecurringMessage, Schedule};

use crate::support::std_class;

#[test]
fn testCannotAddDuplicateMessage() {
    let schedule = Schedule::new(None);
    schedule
        .add([RecurringMessage::cron("* * * * *", std_class(), None).unwrap()])
        .unwrap();

    let error = schedule
        .add([RecurringMessage::cron("* * * * *", std_class(), None).unwrap()])
        .unwrap_err();
    assert_eq!(error.class(), &Class::Logic);
}
