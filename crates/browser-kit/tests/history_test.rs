//! Port of Symfony\Component\BrowserKit\Tests\HistoryTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Tests/HistoryTest.php

use php2rs_rustfony_browser_kit::{Error, History, Request};

fn get(uri: &str) -> Request {
    Request::get(uri, "get")
}

fn uri(history: &History) -> String {
    history.current().unwrap().get_uri().to_owned()
}

#[test]
fn testAdd() {
    let mut history = History::new();
    history.add(&get("http://www.example1.com/"));
    assert_eq!(
        uri(&history),
        "http://www.example1.com/",
        "->add() adds a request to the history"
    );
    history.add(&get("http://www.example2.com/"));
    assert_eq!(
        uri(&history),
        "http://www.example2.com/",
        "->add() adds a request to the history"
    );
    history.add(&get("http://www.example3.com/"));
    history.back().unwrap();
    history.add(&get("http://www.example4.com/"));
    assert_eq!(
        uri(&history),
        "http://www.example4.com/",
        "->add() adds a request to the history"
    );
    history.back().unwrap();
    assert_eq!(
        uri(&history),
        "http://www.example2.com/",
        "->add() adds a request to the history"
    );
}

#[test]
fn testClearIsEmpty() {
    let mut history = History::new();
    history.add(&get("http://www.example.com/"));
    assert!(
        !history.is_empty(),
        "->isEmpty() returns false if the history is not empty"
    );
    history.clear();
    assert!(
        history.is_empty(),
        "->isEmpty() true if the history is empty"
    );
}

#[test]
fn testCurrent() {
    let mut history = History::new();
    assert!(
        matches!(history.current(), Err(Error::Logic(_))),
        "->current() throws a \\LogicException if the history is empty"
    );
    history.add(&get("http://www.example.com/"));
    assert_eq!(
        uri(&history),
        "http://www.example.com/",
        "->current() returns the current request in the history"
    );
}

#[test]
fn testBack() {
    let mut history = History::new();
    history.add(&get("http://www.example.com/"));
    assert!(
        matches!(history.back(), Err(Error::Logic(_))),
        "->current() throws a \\LogicException if the history is already on the first page"
    );
    history.add(&get("http://www.example1.com/"));
    history.back().unwrap();
    assert_eq!(
        uri(&history),
        "http://www.example.com/",
        "->back() returns the previous request in the history"
    );
}

#[test]
fn testForward() {
    let mut history = History::new();
    history.add(&get("http://www.example.com/"));
    history.add(&get("http://www.example1.com/"));
    assert!(
        matches!(history.forward(), Err(Error::Logic(_))),
        "->forward() throws a \\LogicException if the history is already on the last page"
    );
    history.back().unwrap();
    history.forward().unwrap();
    assert_eq!(
        uri(&history),
        "http://www.example1.com/",
        "->forward() returns the next request in the history"
    );
}

#[test]
fn testIsFirstPage() {
    let mut history = History::new();
    history.add(&get("http://www.example.com/"));
    history.add(&get("http://www.example1.com/"));
    history.back().unwrap();
    assert!(!history.is_last_page());
    assert!(history.is_first_page());
}

#[test]
fn testIsLastPage() {
    let mut history = History::new();
    history.add(&get("http://www.example.com/"));
    history.add(&get("http://www.example1.com/"));
    assert!(history.is_last_page());
    assert!(!history.is_first_page());
}

#[test]
fn testIsFirstAndLastPage() {
    let mut history = History::new();
    history.add(&get("http://www.example.com/"));
    assert!(history.is_last_page());
    assert!(history.is_first_page());
}
