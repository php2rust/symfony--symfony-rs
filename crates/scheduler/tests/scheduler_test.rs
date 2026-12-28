//! Port of Tests/SchedulerTest.php.
//!
//! Upstream: symfony/scheduler Tests/SchedulerTest.php

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_scheduler::{Handler, RecurringMessage, Schedule, Scheduler, Stopper};
use symfony_clock::{ClockInterface, MockClock, SharedClock};

const MESSAGE: &str = "Symfony\\Component\\Scheduler\\Tests\\Message";

#[test]
fn testCanRunAndStop() {
    let clock = Arc::new(MockClock::new("now", None).unwrap());
    let count = Arc::new(AtomicI64::new(0));
    let stopper: Arc<OnceLock<Stopper>> = Arc::new(OnceLock::new());

    // class Handler: stops the scheduler at the third message, else
    // sleeps one second.
    let handler: Handler = {
        let (count, stopper, clock) =
            (Arc::clone(&count), Arc::clone(&stopper), Arc::clone(&clock));
        Arc::new(move |_: &Object| {
            if 3 == count.fetch_add(1, Ordering::SeqCst) + 1 {
                stopper.get().expect("the scheduler").stop();
                return Ok(Value::Null);
            }
            ClockInterface::sleep(&*clock, 1.into()).unwrap();
            Ok(Value::Null)
        })
    };
    let message: Object = Arc::new(GenericObject::new(MESSAGE, PhpArray::new()));
    let schedule = Schedule::new(None);
    schedule
        .add([RecurringMessage::every("1 second", message, None, None).unwrap()])
        .unwrap();
    let shared: SharedClock = clock;
    let mut scheduler = Scheduler::new(
        HashMap::from([(MESSAGE.to_owned(), handler)]),
        [schedule],
        Some(shared),
        None,
    );
    stopper.set(scheduler.stopper()).unwrap();

    scheduler.run(Some(100.0)).unwrap();

    assert_eq!(3, count.load(Ordering::SeqCst));
}
