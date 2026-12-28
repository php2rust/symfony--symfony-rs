//! Port of Tests/ScheduleTest.php.
//!
//! Upstream: symfony/scheduler Tests/ScheduleTest.php

use std::sync::Arc;

use php2rs_rustfony_scheduler::event::{FailureEvent, PostRunEvent, PreRunEvent};
use php2rs_rustfony_scheduler::exception::Class;
use php2rs_rustfony_scheduler::generator::StateCache;
use php2rs_rustfony_scheduler::{RecurringMessage, Schedule};
use symfony_cache::ArrayAdapter;
use symfony_deprecation_contracts::collect;
use symfony_event_dispatcher::{EventDispatcher, Listener, ListenerIntrospectionInterface as _};
use symfony_lock::{LockInterface, NoLock};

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

fn cron(expression: &str) -> RecurringMessage {
    RecurringMessage::cron(expression, std_class(), None).unwrap()
}

/// `static fn () => null`.
fn no_op() -> Listener {
    Listener::closure(|_, _, _| Ok(()))
}

/// `array_keys($schedule->getEventDispatcher()->getListeners())`.
fn listened_events(schedule: &Schedule) -> Vec<String> {
    schedule
        .get_event_dispatcher()
        .unwrap()
        .get_all_listeners()
        .into_iter()
        .map(|(event, _)| event)
        .collect()
}

/// The deprecation messages that `f` triggers.
fn deprecations<R>(f: impl FnOnce() -> R) -> Vec<String> {
    collect(f)
        .1
        .into_iter()
        .map(|deprecation| String::from_utf8_lossy(&deprecation.message).into_owned())
        .collect()
}

#[test]
fn testCloneKeepsTheLockAndTheStateAndDetachesTheMessages() {
    let lock: Arc<dyn LockInterface> = Arc::new(NoLock);
    let state = Arc::new(ArrayAdapter::new());
    let schedule = Schedule::new(None);
    schedule
        .lock(Arc::clone(&lock))
        .stateful(StateCache::Pool(Arc::clone(&state) as _));
    schedule.add([cron("* * * * *")]).unwrap();

    let new = schedule.duplicate();
    new.add([cron("*/5 * * * *")]).unwrap();

    assert!(Arc::ptr_eq(&lock, &new.get_lock().unwrap()));
    let Some(StateCache::Pool(kept)) = new.get_state() else {
        panic!("the state is kept");
    };
    assert!(std::ptr::addr_eq(Arc::as_ptr(&state), Arc::as_ptr(&kept)));
    assert_eq!(1, schedule.get_recurring_messages().len());
    assert_eq!(2, new.get_recurring_messages().len());
}

#[test]
fn testTheListenersAreKeptOnTheScheduleItself() {
    let schedule = Schedule::new(None);
    schedule
        .before(no_op(), 0)
        .and_then(|schedule| schedule.after(no_op(), 0))
        .and_then(|schedule| schedule.on_failure(no_op(), 0))
        .unwrap();

    assert_eq!(
        [PreRunEvent::CLASS, PostRunEvent::CLASS, FailureEvent::CLASS].as_slice(),
        listened_events(&schedule)
    );
}

#[test]
fn testCloneDetachesTheListeners() {
    let schedule = Schedule::new(None);
    schedule.before(no_op(), 0).unwrap();

    let new = schedule.duplicate();
    new.after(no_op(), 0).unwrap();

    assert_eq!([PreRunEvent::CLASS].as_slice(), listened_events(&schedule));
    assert_eq!(
        [PreRunEvent::CLASS, PostRunEvent::CLASS].as_slice(),
        listened_events(&new)
    );
}

#[test]
fn testPassingAnEventDispatcherIsDeprecated() {
    assert_eq!(
        ["Since symfony/scheduler 8.2: Passing an event dispatcher to \"Symfony\\Component\\Scheduler\\Schedule::__construct()\" is deprecated, the argument will be removed in 9.0."].as_slice(),
        deprecations(|| Schedule::new(Some(Arc::new(EventDispatcher::new()))))
    );
}

#[test]
fn testWithIsDeprecated() {
    assert_eq!(
        ["Since symfony/scheduler 8.2: The \"Symfony\\Component\\Scheduler\\Schedule::with()\" method is deprecated and will be removed in 9.0, clone the schedule or use \"add()\" on a new \"Symfony\\Component\\Scheduler\\Schedule\" instead."].as_slice(),
        deprecations(|| Schedule::new(None).with([cron("* * * * *")]).unwrap())
    );
}

#[test]
fn testWithDoesNotCarryTheLockAndTheState() {
    let schedule = Schedule::new(None);
    schedule
        .lock(Arc::new(NoLock))
        .stateful(StateCache::Pool(Arc::new(ArrayAdapter::new())));

    let (new, _) = collect(|| schedule.with([cron("* * * * *")]).unwrap());

    assert!(new.get_lock().is_none());
    assert!(new.get_state().is_none());
}
