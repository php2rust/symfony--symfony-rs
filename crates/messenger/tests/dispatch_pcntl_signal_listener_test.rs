//! `DispatchPcntlSignalListener`: a signal that waits (asynchronous
//! signals off) runs its handler when the worker loops, and the
//! subscriber listens to `WorkerRunningEvent` at priority 100, as upstream
//! declares it.
//!
//! Upstream: none

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use php2rs_rustfony_messenger::event::WorkerRunningEvent;
use php2rs_rustfony_messenger::event_listener::DispatchPcntlSignalListener;
use symfony_console::pcntl::{self, SIGUSR1, SignalDisposition};
use symfony_event_dispatcher::{EventSubscriber, Subscription};

use crate::support::plain_worker;

#[test]
fn the_pending_signal_runs_when_the_worker_loops() {
    let received = Arc::new(AtomicI64::new(0));
    let seen = Arc::clone(&received);
    pcntl::pcntl_async_signals(Some(false));
    pcntl::pcntl_signal(
        SIGUSR1,
        SignalDisposition::handler(move |signal| {
            seen.store(signal, Ordering::SeqCst);
            Ok(())
        }),
    )
    .unwrap();
    pcntl::posix_kill(pcntl::posix_getpid(), SIGUSR1).unwrap();
    let before = received.load(Ordering::SeqCst);

    DispatchPcntlSignalListener::new()
        .on_worker_running(&WorkerRunningEvent::new(plain_worker(), false))
        .unwrap();

    pcntl::pcntl_signal(SIGUSR1, SignalDisposition::Default).unwrap();
    assert_eq!((0, SIGUSR1), (before, received.load(Ordering::SeqCst)));
}

#[test]
fn listens_to_worker_running_at_priority_100() {
    let events: Vec<(String, i64)> = DispatchPcntlSignalListener::new()
        .subscribed_events()
        .into_iter()
        .map(|(event, subscription)| match subscription {
            Subscription::Prioritized(_, priority) => (event.to_string(), priority),
            other => panic!("no priority: {other:?}"),
        })
        .collect();
    assert_eq!(vec![(WorkerRunningEvent::CLASS.to_owned(), 100)], events);
}
