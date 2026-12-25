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

/// `$this->assertSame($expected, $schedule->getRecurringMessages())`.
fn assert_messages(expected: &[RecurringMessage], schedule: &Schedule) {
    let messages = schedule.get_recurring_messages();
    assert_eq!(expected.len(), messages.len());
    for (expected, message) in expected.iter().zip(&messages) {
        assert!(expected.same(message));
    }
}

#[test]
fn testCanAddCronMessagesWithDifferentTimezones() {
    let cron = |timezone: Option<&str>| {
        RecurringMessage::cron("0 9 * * *", std_class(), timezone.map(Into::into)).unwrap()
    };
    let messages = [
        cron(Some("Europe/Paris")),
        cron(Some("Asia/Tokyo")),
        cron(None),
    ];

    let schedule = Schedule::new(None);
    schedule.add(messages.clone()).unwrap();

    assert_messages(&messages, &schedule);
}

#[test]
fn testCanAddPeriodicMessagesWithDifferentTimeBounds() {
    let every = |from: &str, until: Option<&str>| {
        RecurringMessage::every(86400, std_class(), Some(from.into()), until.map(Into::into))
            .unwrap()
    };
    let messages = [
        every("09:00 UTC", None),
        every("15:00 UTC", None),
        every("09:00 UTC", Some("next Friday")),
    ];

    let schedule = Schedule::new(None);
    schedule.add(messages.clone()).unwrap();

    assert_messages(&messages, &schedule);
    assert_ne!(
        messages[0].with_jitter(60).get_id(),
        messages[1].with_jitter(60).get_id()
    );
}
