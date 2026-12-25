//! Port of SignalRegistryTest.php, with upstream's names and assertions,
//! on this port's pcntl emulation (`php2rs_rustfony_console::pcntl`).
//!
//! PHPUnit's `tearDown()` is [`TearDown`], dropped at the end of each
//! test. A PHP closure that sets a variable by reference is a closure
//! over a shared flag. The test's reflection on `$signalHandlers` is
//! `handlers_for_signal()`.
//!
//! Upstream: symfony/console Tests/SignalRegistry/SignalRegistryTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_rustfony_console::pcntl::{
    self, SIGALRM, SIGINT, SIGTERM, SIGUSR1, SIGUSR2, SignalDisposition, posix_getpid, posix_kill,
};
use php2rs_rustfony_console::signal_registry::signal_registry::{SignalHandler, SignalRegistry};

/// `tearDown()`.
struct TearDown;

impl Drop for TearDown {
    fn drop(&mut self) {
        pcntl::pcntl_async_signals(Some(false));
        // We reset all signals to their default value to avoid side effects
        for signal in [SIGINT, SIGTERM, SIGUSR1, SIGUSR2, SIGALRM] {
            pcntl::pcntl_signal(signal, SignalDisposition::Default).unwrap();
        }
    }
}

/// A flag a handler sets (`use (&$isHandled)`).
fn flag() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

/// `static function () use (&$isHandled) { $isHandled = true; }`.
fn setter(flag: &Arc<AtomicBool>) -> SignalHandler {
    let flag = Arc::clone(flag);
    Arc::new(move |_, _| {
        flag.store(true, Ordering::SeqCst);
        Ok(())
    })
}

/// The same, installed with `pcntl_signal()`.
fn pcntl_setter(flag: &Arc<AtomicBool>) -> SignalDisposition {
    let flag = Arc::clone(flag);
    SignalDisposition::handler(move |_| {
        flag.store(true, Ordering::SeqCst);
        Ok(())
    })
}

fn is_set(flag: &AtomicBool) -> bool {
    flag.load(Ordering::SeqCst)
}

/// `static function () {}`.
fn noop() -> SignalHandler {
    Arc::new(|_, _| Ok(()))
}

fn same(a: &[SignalHandler], b: &[SignalHandler]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Arc::ptr_eq(a, b))
}

#[test]
fn testOneCallbackForASignalSignalIsHandled() {
    let _tear_down = TearDown;
    let signal_registry = SignalRegistry::new();

    let is_handled = flag();
    signal_registry
        .register(SIGUSR1, setter(&is_handled))
        .unwrap();

    posix_kill(posix_getpid(), SIGUSR1).unwrap();

    assert!(is_set(&is_handled));
}

#[test]
fn testTwoCallbacksForASignalBothCallbacksAreCalled() {
    let _tear_down = TearDown;
    let signal_registry = SignalRegistry::new();

    let is_handled1 = flag();
    signal_registry
        .register(SIGUSR1, setter(&is_handled1))
        .unwrap();

    let is_handled2 = flag();
    signal_registry
        .register(SIGUSR1, setter(&is_handled2))
        .unwrap();

    posix_kill(posix_getpid(), SIGUSR1).unwrap();

    assert!(is_set(&is_handled1));
    assert!(is_set(&is_handled2));
}

#[test]
fn testTwoSignalsSignalsAreHandled() {
    let _tear_down = TearDown;
    let signal_registry = SignalRegistry::new();

    let is_handled1 = flag();
    let is_handled2 = flag();

    signal_registry
        .register(SIGUSR1, setter(&is_handled1))
        .unwrap();

    posix_kill(posix_getpid(), SIGUSR1).unwrap();

    assert!(is_set(&is_handled1));
    assert!(!is_set(&is_handled2));

    signal_registry
        .register(SIGUSR2, setter(&is_handled2))
        .unwrap();

    posix_kill(posix_getpid(), SIGUSR2).unwrap();

    assert!(is_set(&is_handled2));
}

#[test]
fn testTwoCallbacksForASignalPreviousAndRegisteredCallbacksWereCalled() {
    let _tear_down = TearDown;
    let signal_registry = SignalRegistry::new();

    let is_handled1 = flag();
    pcntl::pcntl_signal(SIGUSR1, pcntl_setter(&is_handled1)).unwrap();

    let is_handled2 = flag();
    signal_registry
        .register(SIGUSR1, setter(&is_handled2))
        .unwrap();

    posix_kill(posix_getpid(), SIGUSR1).unwrap();

    assert!(is_set(&is_handled1));
    assert!(is_set(&is_handled2));
}

#[test]
fn testTwoCallbacksForASignalPreviousCallbackFromAnotherRegistry() {
    let _tear_down = TearDown;
    let signal_registry1 = SignalRegistry::new();

    let is_handled1 = flag();
    signal_registry1
        .register(SIGUSR1, setter(&is_handled1))
        .unwrap();

    let signal_registry2 = SignalRegistry::new();

    let is_handled2 = flag();
    signal_registry2
        .register(SIGUSR1, setter(&is_handled2))
        .unwrap();

    posix_kill(posix_getpid(), SIGUSR1).unwrap();

    assert!(is_set(&is_handled1));
    assert!(is_set(&is_handled2));
}

#[test]
fn testPushPopIsolatesHandlers() {
    let _tear_down = TearDown;
    let registry = SignalRegistry::new();

    let signal = SIGUSR1;

    let handler1 = noop();
    let handler2 = noop();

    registry.push_current_handlers().unwrap();
    registry.register(signal, Arc::clone(&handler1)).unwrap();

    assert_eq!(1, registry.handlers_for_signal(signal).len());

    registry.push_current_handlers().unwrap();
    registry.register(signal, Arc::clone(&handler2)).unwrap();

    assert_eq!(1, registry.handlers_for_signal(signal).len());
    assert!(same(&[handler2], &registry.handlers_for_signal(signal)));

    registry.pop_previous_handlers().unwrap();

    assert_eq!(1, registry.handlers_for_signal(signal).len());
    assert!(same(&[handler1], &registry.handlers_for_signal(signal)));

    registry.pop_previous_handlers().unwrap();

    assert_eq!(0, registry.handlers_for_signal(signal).len());
}

#[test]
fn testPushCurrentHandlersRestoresOriginalHandler() {
    let _tear_down = TearDown;
    let registry = SignalRegistry::new();

    let previous_handler_called = flag();
    pcntl::pcntl_signal(SIGUSR1, pcntl_setter(&previous_handler_called)).unwrap();

    let registered_handler_called = flag();
    registry
        .register(SIGUSR1, setter(&registered_handler_called))
        .unwrap();

    registry.push_current_handlers().unwrap();

    posix_kill(posix_getpid(), SIGUSR1).unwrap();

    assert!(is_set(&previous_handler_called));
    assert!(!is_set(&registered_handler_called));
}

#[test]
fn testPopPreviousHandlersRestoresPreviousOsHandler() {
    let _tear_down = TearDown;
    let registry = SignalRegistry::new();

    let outer_handler_called = flag();
    registry
        .register(SIGUSR1, setter(&outer_handler_called))
        .unwrap();

    registry.push_current_handlers().unwrap();

    let inner_handler_called = flag();
    registry
        .register(SIGUSR2, setter(&inner_handler_called))
        .unwrap();

    registry.pop_previous_handlers().unwrap();

    posix_kill(posix_getpid(), SIGUSR1).unwrap();

    assert!(is_set(&outer_handler_called));
    assert!(!is_set(&inner_handler_called));
}

#[test]
fn testPopPreviousHandlersRestoresPreviousOsHandlerForSameSignal() {
    let _tear_down = TearDown;
    let registry = SignalRegistry::new();

    let outer_handler_called = flag();
    registry
        .register(SIGUSR1, setter(&outer_handler_called))
        .unwrap();

    registry.push_current_handlers().unwrap();

    let inner_handler_called = flag();
    registry
        .register(SIGUSR1, setter(&inner_handler_called))
        .unwrap();

    registry.pop_previous_handlers().unwrap();

    posix_kill(posix_getpid(), SIGUSR1).unwrap();

    assert!(is_set(&outer_handler_called));
    assert!(!is_set(&inner_handler_called));
}

#[test]
fn testRestoreOriginalOnEmptyAfterPop() {
    let _tear_down = TearDown;
    let registry = SignalRegistry::new();

    let signal = SIGUSR2;

    let original = pcntl::pcntl_signal_get_handler(signal).unwrap();

    let handler = noop();

    registry.push_current_handlers().unwrap();
    registry.register(signal, handler).unwrap();

    assert_ne!(original, pcntl::pcntl_signal_get_handler(signal).unwrap());

    registry.pop_previous_handlers().unwrap();

    assert_eq!(original, pcntl::pcntl_signal_get_handler(signal).unwrap());
}

#[test]
fn testPopPreviousHandlersCancelsThePendingAlarm() {
    let _tear_down = TearDown;
    let registry = SignalRegistry::new();
    registry.push_current_handlers().unwrap();
    registry.register(SIGALRM, noop()).unwrap();
    registry.schedule_alarm(600);

    registry.pop_previous_handlers().unwrap();

    assert!(matches!(
        pcntl::pcntl_signal_get_handler(SIGALRM).unwrap(),
        SignalDisposition::Default
    ));
    assert_eq!(0, pcntl::pcntl_alarm(0));
}

#[test]
fn testPopPreviousHandlersKeepsThePendingAlarmOfTheOuterScope() {
    let _tear_down = TearDown;
    let registry = SignalRegistry::new();
    registry.push_current_handlers().unwrap();
    registry.register(SIGALRM, noop()).unwrap();
    registry.schedule_alarm(600);

    registry.push_current_handlers().unwrap();
    registry.register(SIGALRM, noop()).unwrap();
    registry.pop_previous_handlers().unwrap();

    assert!(pcntl::pcntl_alarm(0) > 0);
}

#[test]
fn testPopPreviousHandlersKeepsThePendingAlarmOfAScopeFurtherOut() {
    let _tear_down = TearDown;
    let registry = SignalRegistry::new();
    registry.push_current_handlers().unwrap();
    registry.register(SIGALRM, noop()).unwrap();
    registry.schedule_alarm(600);

    registry.push_current_handlers().unwrap();
    registry.register(SIGUSR1, noop()).unwrap();

    registry.push_current_handlers().unwrap();
    registry.register(SIGALRM, noop()).unwrap();
    registry.pop_previous_handlers().unwrap();

    assert!(pcntl::pcntl_alarm(0) > 0);
}

#[test]
fn testPopPreviousHandlersKeepsThePendingAlarmOfAnotherRegistry() {
    let _tear_down = TearDown;
    let outer_registry = SignalRegistry::new();
    outer_registry.push_current_handlers().unwrap();
    outer_registry.register(SIGALRM, noop()).unwrap();
    outer_registry.schedule_alarm(600);
    let outer = pcntl::pcntl_signal_get_handler(SIGALRM).unwrap();

    let inner_registry = SignalRegistry::new();
    inner_registry.push_current_handlers().unwrap();
    inner_registry.register(SIGALRM, noop()).unwrap();
    inner_registry.schedule_alarm(600);
    inner_registry.pop_previous_handlers().unwrap();

    let restored = pcntl::pcntl_signal_get_handler(SIGALRM).unwrap();
    assert!(pcntl::same_callback(
        outer.callback().unwrap(),
        restored.callback().unwrap()
    ));
    assert!(pcntl::pcntl_alarm(0) > 0);
}

#[test]
fn testPopPreviousHandlersKeepsAnAlarmItDidNotSchedule() {
    let _tear_down = TearDown;
    pcntl::pcntl_alarm(600);

    let registry = SignalRegistry::new();
    registry.push_current_handlers().unwrap();
    registry.register(SIGALRM, noop()).unwrap();
    registry.pop_previous_handlers().unwrap();

    assert!(pcntl::pcntl_alarm(0) > 0);
}
