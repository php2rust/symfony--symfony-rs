//! ExceptionTest.php at symfony/filesystem v8.1.9.
//!
//! Upstream: symfony/filesystem Tests/ExceptionTest.php

use symfony_filesystem::{Class, Error};

#[test]
fn testGetPath() {
    let e = Error::io("", Some(b"/foo"));
    assert_eq!(Some(&b"/foo"[..]), e.path(), "The pass should be returned.");
}

#[test]
fn testGeneratedMessage() {
    let e = Error::file_not_found_with(None, Some(b"/foo"));
    assert_eq!(Class::FileNotFound, e.class());
    assert_eq!(Some(&b"/foo"[..]), e.path());
    assert_eq!(
        b"File \"/foo\" could not be found.",
        e.message(),
        "A message should be generated."
    );
}

#[test]
fn testGeneratedMessageWithoutPath() {
    let e = Error::file_not_found_with(None, None);
    assert_eq!(
        b"File could not be found.",
        e.message(),
        "A message should be generated."
    );
}

#[test]
fn testCustomMessage() {
    let e = Error::file_not_found_with(Some(b"bar"), Some(b"/foo"));
    assert_eq!(
        b"bar",
        e.message(),
        "A custom message should be possible still."
    );
}
