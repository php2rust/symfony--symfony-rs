//! Port of Symfony\Component\HttpClient\Tests\Har\HarFileTest.php.
//!
//! `testStartedDateTimeWithoutTheClockComponent` is n/a in the parity
//! manifest: this crate always has the Clock component.
//!
//! Upstream: symfony/http-client Tests/Har/HarFileTest.php

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_http_client::{HarFile, Result};
use symfony_clock::{Clock, MockClock, NativeClock};

use crate::http_client_test_case::expect_exception;

const NOT_FOUND: &str = "Symfony\\Component\\HttpClient\\Exception\\HarEntryNotFoundException";

/// `HarFile::createEntry($method, $url, $requestBody, [], $status, [], $content)`.
fn entry(
    method: &str,
    url: &str,
    request_body: Option<&[u8]>,
    status: i64,
    content: &str,
) -> PhpArray {
    HarFile::create_entry(
        method,
        url.as_bytes(),
        request_body,
        &PhpArray::new(),
        status,
        &PhpArray::new(),
        content.as_bytes(),
    )
}

/// `$har->toArray()['log']['entries']`.
pub fn entries(har: &HarFile) -> PhpArray {
    let har = har.to_array();
    let log = har.get(&Key::from("log")).and_then(Value::as_array);
    log.and_then(|log| log.get(&Key::from("entries")))
        .and_then(Value::as_array)
        .cloned()
        .unwrap()
}

/// The tests that set the global clock take this lock.
pub fn global_clock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `$this->dir`, removed at the end of the test.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        let name = format!("sf_har_file_test_{}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn testStartedDateTimeIsInUtc() {
    let _clock = global_clock();
    let clock = MockClock::new("2026-01-01 12:00:00.123", Some("Europe/Paris".into())).unwrap();
    Clock::set(Arc::new(clock));

    let mut har = HarFile::create();
    har.add_entry(entry("GET", "https://example.com/", None, 200, ""));
    Clock::set(Arc::new(NativeClock::new(None).unwrap()));

    let entries = entries(&har);
    let first = entries.get(&Key::Int(0)).and_then(Value::as_array).unwrap();
    assert_eq!(
        Some(&Value::from("2026-01-01T11:00:00.123Z")),
        first.get(&Key::from("startedDateTime"))
    );
}

#[test]
fn testUpdateAppendsAndReturnsTheIndex() {
    let dir = Dir::new();
    let records = dir.0.join("records");
    let file = records.join("my.har");
    let path = php2rs_compatibility_tools::value::path::from_path(&file);
    let add = |har: &mut HarFile| -> Result<usize> {
        Ok(har.add_entry(entry("GET", "https://example.com/café", None, 200, "é")))
    };

    assert_eq!(0, HarFile::update(&path, add).unwrap());
    assert_eq!(1, HarFile::update(&path, add).unwrap());

    let files: Vec<PathBuf> = fs::read_dir(&records)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(vec![file.clone()], files);
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("\"url\": \"https://example.com/café\"")
    );
    assert_eq!(2, entries(&HarFile::from_file(&path).unwrap()).len());
}

#[test]
fn testFindEntryIndexServesRepeatedEntriesInOrder() {
    let url = "https://example.com/poll";
    let mut har = HarFile::create();
    har.add_entry(entry("GET", url, None, 202, ""));
    har.add_entry(entry("GET", url, None, 200, ""));

    let find = |consumed: &[usize], reuse_last_match| {
        har.find_entry_index("GET", url.as_bytes(), None, consumed, reuse_last_match)
    };
    assert_eq!(0, find(&[], true).unwrap());
    assert_eq!(1, find(&[0], true).unwrap());
    assert_eq!(1, find(&[0, 1], true).unwrap());

    expect_exception(find(&[0, 1], false), NOT_FOUND);
}

#[test]
fn testFindEntryIndexComparesMethodUrlAndBody() {
    let mut har = HarFile::create();
    har.add_entry(entry(
        "POST",
        "https://example.com/a",
        Some(b"plain"),
        200,
        "",
    ));
    har.add_entry(entry(
        "POST",
        "https://example.com/a",
        Some(b"\xFF\xFE"),
        200,
        "",
    ));
    har.add_entry(entry("GET", "https://example.com/b", None, 200, ""));

    let find = |method: &str, url: &str, body: Option<&[u8]>| {
        har.find_entry_index(method, url.as_bytes(), body, &[], true)
    };
    let a = "https://example.com/a";
    let b = "https://example.com/b";
    assert_eq!(0, find("POST", a, Some(b"plain")).unwrap());
    assert_eq!(1, find("POST", a, Some(b"\xFF\xFE")).unwrap());
    assert_eq!(0, find("POST", a, None).unwrap());
    assert_eq!(2, find("GET", b, Some(b"")).unwrap());

    expect_exception(find("GET", a, None), NOT_FOUND);
    expect_exception(find("POST", "https://example.com/c", None), NOT_FOUND);
    expect_exception(find("POST", a, Some(b"other")), NOT_FOUND);
    expect_exception(find("GET", b, Some(b"body")), NOT_FOUND);
}
