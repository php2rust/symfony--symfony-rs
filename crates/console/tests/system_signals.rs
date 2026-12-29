//! Signals that another process sends reach the handlers of
//! `php2rs_rustfony_console::pcntl`, as PHP's `pcntl_signal()` promises.
//!
//! Only on Linux: the test needs a signal that no other test uses, because
//! the tests share one process.
//!
//! Upstream: none

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, reason = "a panic is a test failure")]

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use php2rs_rustfony_console::pcntl::{self, SIGPWR, SignalDisposition};

/// `kill -PWR` of this process, from another one.
fn kill() {
    let pid = std::process::id().to_string();
    let status = Command::new("sh")
        .args(["-c", "kill -PWR \"$1\"", "sh", &pid])
        .status();
    assert!(status.unwrap().success());
}

#[test]
fn signals_of_another_process_reach_the_handler() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let handler = SignalDisposition::handler(move |signal| {
        assert_eq!(signal, SIGPWR);
        counter.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    pcntl::pcntl_signal(SIGPWR, handler).unwrap();
    pcntl::pcntl_signal_dispatch().unwrap();

    // With asynchronous signals off, the handler waits for the dispatch.
    kill();
    pcntl::tick().unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    pcntl::pcntl_signal_dispatch().unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // With them on, it runs in a sleep, and ends it.
    pcntl::pcntl_async_signals(Some(true));
    let sender = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(50));
        kill();
    });
    let start = Instant::now();
    pcntl::usleep(30_000_000).unwrap();
    assert!(start.elapsed() < Duration::from_secs(20));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    sender.join().unwrap();

    pcntl::pcntl_signal(SIGPWR, SignalDisposition::Ignore).unwrap();
    kill();
    pcntl::tick().unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}
