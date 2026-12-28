//! Upstream: symfony/tui Tests/Loop/AdaptativeTickerTest.php
#![expect(
    clippy::disallowed_types,
    reason = "the ticker takes its runtime as Rc<RefCell<dyn TickRuntimeInterface>>"
)]

use std::cell::RefCell;
use std::rc::Rc;

use php2rs_rustfony_tui::r#loop::{AdaptativeTicker, TickRuntimeInterface};
use revolt_event_loop::EventLoop;

/// `TestTickRuntime`.
struct TestTickRuntime;

impl TickRuntimeInterface for TestTickRuntime {
    fn tick(&mut self) {}

    fn is_running(&self) -> bool {
        true
    }
}

fn runtime() -> Rc<RefCell<TestTickRuntime>> {
    Rc::new(RefCell::new(TestTickRuntime))
}

#[test]
fn testRefreshSchedulesIdlePollingWhenTickStateIsUnknown() {
    let ticker = AdaptativeTicker::new(runtime());

    ticker.refresh(true, false, None, true, None).unwrap();

    assert_eq!(Some(0.25), ticker.get_interval());
    assert!(ticker.get_callback_id().is_some());
    ticker.stop();
}

#[test]
fn testRefreshDisablesPollingWhenExplicitlyIdleWithoutOtherWork() {
    let ticker = AdaptativeTicker::new(runtime());

    ticker
        .refresh(true, false, None, true, Some(false))
        .unwrap();

    assert_eq!(None, ticker.get_interval());
    assert_eq!(None, ticker.get_callback_id());
    ticker.stop();
}

#[test]
fn testRefreshUsesSmallestIntervalAcrossSignals() {
    let ticker = AdaptativeTicker::new(runtime());

    ticker.refresh(true, true, Some(0.2), true, None).unwrap();

    assert_eq!(Some(0.01), ticker.get_interval());
    ticker.stop();
}

#[test]
fn testRefreshUsesScheduledDelayWhenNoRenderOrTickPolling() {
    let ticker = AdaptativeTicker::new(runtime());

    ticker
        .refresh(true, false, Some(0.05), false, None)
        .unwrap();

    assert_eq!(Some(0.05), ticker.get_interval());
    ticker.stop();
}

#[test]
fn testATickerDroppedWithoutStoppingLeavesNothingHeld() {
    let runtime = runtime();
    let ticker = AdaptativeTicker::new(runtime.clone());
    ticker.refresh(true, true, None, false, None).unwrap();
    let callback_id = ticker.get_callback_id().unwrap();
    let reference = Rc::downgrade(&runtime);

    drop((ticker, runtime));

    assert!(
        reference.upgrade().is_none(),
        "The event loop does not hold the runtime."
    );
    assert!(
        !EventLoop::get_identifiers().contains(&callback_id),
        "Its callback is canceled."
    );
}

#[test]
fn testStopClearsCurrentSchedule() {
    let ticker = AdaptativeTicker::new(runtime());

    ticker.refresh(true, true, None, false, None).unwrap();
    assert!(ticker.get_callback_id().is_some());

    ticker.stop();

    assert_eq!(None, ticker.get_interval());
    assert_eq!(None, ticker.get_callback_id());
}
