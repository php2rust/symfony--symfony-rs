//! Upstream: symfony/phpunit-bridge Tests/HttpRecorderTest.php
//!
//! The session is the one of the thread, and each test runs on its own
//! thread, so `tearDown()` has nothing to do.

use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_phpunit_bridge::http_recorder::HttpRecorder;
use symfony_http_client::recorder::{RecorderConfigurationInterface, RecorderMode};

/// `'/tmp/'.uniqid($prefix, true).'.har'`.
fn unique(prefix: &str) -> String {
    static NUMBER: AtomicUsize = AtomicUsize::new(0);
    format!(
        "/tmp/{prefix}{}.har",
        NUMBER.fetch_add(1, Ordering::Relaxed)
    )
}

fn assert_is_reset(recorder: HttpRecorder) {
    assert_eq!(RecorderMode::Passthrough, recorder.get_mode());
    assert_eq!(Vec::<u8>::new(), recorder.get_har_file_path());
    assert_eq!(Vec::<usize>::new(), recorder.get_consumed_entries());
    assert_eq!(Vec::<Vec<u8>>::new(), HttpRecorder::get_misses());
}

#[test]
fn testDefaultValues() {
    assert_is_reset(HttpRecorder);
}

#[test]
fn testConfigureIsVisibleFromEveryInstance() {
    HttpRecorder::configure(RecorderMode::Missing, "/tmp/x.har");

    assert_eq!(RecorderMode::Missing, HttpRecorder.get_mode());
    assert_eq!(b"/tmp/x.har".to_vec(), HttpRecorder.get_har_file_path());
}

#[test]
fn testConsumedEntriesAndMissesAreSharedByEveryInstanceUntilTheNextConfiguration() {
    HttpRecorder::configure(RecorderMode::Replay, "/tmp/x.har");

    HttpRecorder.consume_entry(0);
    HttpRecorder.consume_entry(1);
    HttpRecorder.report_miss("GET", b"https://example.com/");

    assert_eq!(vec![0, 1], HttpRecorder.get_consumed_entries());
    assert_eq!(
        vec![b"GET https://example.com/".to_vec()],
        HttpRecorder::get_misses()
    );

    HttpRecorder::configure(RecorderMode::Replay, "/tmp/x.har");

    assert_eq!(Vec::<usize>::new(), HttpRecorder.get_consumed_entries());
    assert_eq!(Vec::<Vec<u8>>::new(), HttpRecorder::get_misses());
}

#[test]
fn testRecordingContinuesTheEntriesRecordedEarlierIntoTheSameFile() {
    let shared = unique("shared_");

    HttpRecorder::configure(RecorderMode::Record, shared.as_str());
    HttpRecorder.consume_entry(0);

    HttpRecorder::configure(RecorderMode::Record, unique("other_"));
    assert_eq!(Vec::<usize>::new(), HttpRecorder.get_consumed_entries());

    HttpRecorder::configure(RecorderMode::Replay, shared.as_str());
    assert_eq!(Vec::<usize>::new(), HttpRecorder.get_consumed_entries());

    HttpRecorder::configure(RecorderMode::Record, shared);
    assert_eq!(vec![0], HttpRecorder.get_consumed_entries());
}

#[test]
fn testReset() {
    HttpRecorder::configure(RecorderMode::Replay, "/tmp/x.har");

    let recorder = HttpRecorder;
    recorder.consume_entry(0);
    recorder.report_miss("GET", b"https://example.com/");

    HttpRecorder::reset();

    assert_is_reset(recorder);
}
