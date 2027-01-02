//! Upstream: symfony/tui Tests/Loop/TickSchedulerTest.php
#![expect(
    clippy::disallowed_types,
    reason = "the callbacks and the test share the call count, as PHP's `use (&$calls)`"
)]

use std::cell::Cell;
use std::rc::Rc;

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::r#loop::{LoopClock, TickScheduler};

/// `hrtime(true) / 1e9`.
fn hrtime() -> f64 {
    LoopClock::default().now()
}

/// A callback that counts its calls, and the count.
fn counter() -> (impl FnMut() + 'static, Rc<Cell<i64>>) {
    let calls = Rc::new(Cell::new(0));
    let sink = Rc::clone(&calls);
    (move || sink.set(sink.get() + 1), calls)
}

#[test]
fn testScheduleRejectsNonPositiveIntervals() {
    let scheduler = TickScheduler::new();

    assert!(matches!(
        scheduler.schedule(|| {}, 0.0),
        Err(Exception::InvalidArgument(_))
    ));
}

#[test]
fn testRunDueExecutesAndReschedulesCallbacks() {
    let scheduler = TickScheduler::new();
    let (callback, calls) = counter();
    let start = hrtime();

    scheduler.schedule(callback, 0.5).unwrap();

    scheduler.run_due(Some(start + 0.10));
    assert_eq!(calls.get(), 0);

    // Due at 0.50 but the loop only came back at 0.95, so this run is
    // late; the period it belongs to still ends at 1.00. Polling away from
    // the period boundaries keeps the counts below independent of the
    // offset between $start and the clock reading made by schedule().
    scheduler.run_due(Some(start + 0.95));
    assert_eq!(calls.get(), 1);

    // Being served late does not push the following period back.
    scheduler.run_due(Some(start + 1.20));
    assert_eq!(calls.get(), 2);

    scheduler.run_due(Some(start + 1.60));
    assert_eq!(calls.get(), 3);
}

#[test]
fn testRunDueDoesNotDriftBehindTheInterval() {
    let scheduler = TickScheduler::new();
    let (callback, calls) = counter();
    let start = hrtime();

    scheduler.schedule(callback, 0.100).unwrap();

    // A loop polling every 30 ms cannot land on the 100 ms boundary, but
    // the rate it serves must still be one call per 100 ms. The window ends
    // at 6.06 rather than on a period boundary so that the last period is
    // served whichever side of $start the clock reading made by schedule()
    // fell on.
    for i in 1..=202 {
        scheduler.run_due(Some(start + f64::from(i) * 0.030));
    }

    assert_eq!(calls.get(), 60);
}

#[test]
fn testRunDueSkipsPeriodsMissedWhileTheLoopWasStalled() {
    let scheduler = TickScheduler::new();
    let (callback, calls) = counter();
    let start = hrtime();

    scheduler.schedule(callback, 0.100).unwrap();

    // Nine periods went by unserved while the loop was away.
    scheduler.run_due(Some(start + 0.95));
    assert_eq!(calls.get(), 1);

    // The loop is back and polling every 10 ms. The missed periods are
    // dropped, so the next 100 ms hold one more call rather than replaying
    // the backlog one poll at a time.
    for i in 1..=10 {
        scheduler.run_due(Some(start + 0.95 + f64::from(i) * 0.010));
    }

    assert_eq!(calls.get(), 2);
}

#[test]
fn testCancelPreventsFutureExecution() {
    let scheduler = TickScheduler::new();
    let (callback, calls) = counter();
    let start = hrtime();

    let id = scheduler.schedule(callback, 0.01).unwrap();

    scheduler.cancel(&id);
    scheduler.run_due(Some(start + 1.0));

    assert_eq!(calls.get(), 0);
}

#[test]
fn testGetNextDelayReturnsNullWhenNoIntervals() {
    let scheduler = TickScheduler::new();

    assert_eq!(scheduler.get_next_delay(None), None);
}

#[test]
fn testGetNextDelayReturnsSmallestDelay() {
    let scheduler = TickScheduler::new();
    let start = hrtime();

    scheduler.schedule(|| {}, 0.5).unwrap();
    scheduler.schedule(|| {}, 1.0).unwrap();

    let delay = scheduler.get_next_delay(Some(start + 0.25)).unwrap();

    assert!(delay >= 0.001);
    assert!(delay < 0.5);
}

#[test]
fn testIntervalsAreTimedOnTheMonotonicClock() {
    let scheduler = TickScheduler::new();
    scheduler.schedule(|| {}, 0.5).unwrap();

    let delay = scheduler.get_next_delay(Some(hrtime())).unwrap();

    assert!(delay > 0.25);
    assert!(delay <= 0.5);
}
