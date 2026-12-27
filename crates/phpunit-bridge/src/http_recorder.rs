//! `HttpRecorder`: the recorder configuration driven by `#[UseRecord]`,
//! read by `RecorderHttpClient` at each request.
//!
//! PHP keeps the session in static properties of the process, which runs
//! one test at a time. Rust's test runner gives each test its own thread,
//! so the session is the one of the current thread. The entries recorded
//! earlier into a file are kept for the whole process, as upstream, so
//! that the tests that share a file all add their entries to it; such
//! tests must not record at the same time (`--test-threads=1`).
//!
//! Upstream: symfony/phpunit-bridge HttpRecorder.php

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use symfony_http_client::recorder::{RecorderConfigurationInterface, RecorderMode};

/// `$mode`, `$harFilePath`, `$consumedEntries` and `$misses`.
#[derive(Default)]
struct Session {
    mode: RecorderMode,
    har_file_path: Vec<u8>,
    consumed_entries: Vec<usize>,
    misses: Vec<Vec<u8>>,
}

thread_local! {
    static SESSION: RefCell<Session> = RefCell::default();
}

/// `$recordedEntries`: the entries by HAR file.
type RecordedEntries = HashMap<Vec<u8>, Vec<usize>>;

fn recorded_entries() -> MutexGuard<'static, RecordedEntries> {
    static RECORDED: LazyLock<Mutex<RecordedEntries>> = LazyLock::new(Mutex::default);

    RECORDED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `HttpRecorder`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HttpRecorder;

impl HttpRecorder {
    /// `HttpRecorder::configure($mode, $harFilePath)`: starts a recording
    /// session, which ends with the next call to this method or to
    /// [`reset`](Self::reset).
    ///
    /// In record mode, a session continues the ones recorded earlier in the
    /// process into the same file.
    pub fn configure(mode: RecorderMode, har_file_path: impl Into<Vec<u8>>) {
        let har_file_path = har_file_path.into();
        let consumed_entries = if mode == RecorderMode::Record {
            recorded_entries()
                .get(&har_file_path)
                .cloned()
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        SESSION.set(Session {
            mode,
            har_file_path,
            consumed_entries,
            misses: Vec::new(),
        });
    }

    /// `HttpRecorder::reset()`.
    pub fn reset() {
        SESSION.set(Session::default());
    }

    /// `HttpRecorder::getMisses()`: the requests of the current session
    /// that had no recorded response, as "METHOD url".
    pub fn get_misses() -> Vec<Vec<u8>> {
        SESSION.with_borrow(|session| session.misses.clone())
    }
}

impl RecorderConfigurationInterface for HttpRecorder {
    fn get_mode(&self) -> RecorderMode {
        SESSION.with_borrow(|session| session.mode)
    }

    fn get_har_file_path(&self) -> Vec<u8> {
        SESSION.with_borrow(|session| session.har_file_path.clone())
    }

    fn get_consumed_entries(&self) -> Vec<usize> {
        SESSION.with_borrow(|session| session.consumed_entries.clone())
    }

    fn consume_entry(&self, index: usize) {
        SESSION.with_borrow_mut(|session| {
            session.consumed_entries.push(index);

            if session.mode == RecorderMode::Record {
                recorded_entries()
                    .entry(session.har_file_path.clone())
                    .or_default()
                    .push(index);
            }
        });
    }

    fn report_miss(&self, method: &str, url: &[u8]) {
        let miss = [method.as_bytes(), b" ", url].concat();
        SESSION.with_borrow_mut(|session| session.misses.push(miss));
    }
}
