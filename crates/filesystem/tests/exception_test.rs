//! ExceptionTest.php at symfony/filesystem v8.1.15: `IOException`'s path and
//! `FileNotFoundException`'s generated messages.
//!
//! Upstream: symfony/filesystem Tests/ExceptionTest.php

use php2rs_rustfony_filesystem::{Class, Error};

#[test]
fn testGetPath() {
    let e = Error::io("", Some(b"/foo"));
    assert_eq!(
        e.path(),
        Some(b"/foo".as_slice()),
        "The pass should be returned."
    );
}

#[test]
fn testGeneratedMessage() {
    let e = Error::file_not_found_with(None, Some(b"/foo"));
    assert_eq!(e.class(), Class::FileNotFound);
    assert_eq!(e.path(), Some(b"/foo".as_slice()));
    assert_eq!(
        e.message(),
        b"File \"/foo\" could not be found.",
        "A message should be generated."
    );
}

#[test]
fn testGeneratedMessageWithoutPath() {
    let e = Error::file_not_found_with(None, None);
    assert_eq!(
        e.message(),
        b"File could not be found.",
        "A message should be generated."
    );
}

#[test]
fn testCustomMessage() {
    let e = Error::file_not_found_with(Some(b"bar"), Some(b"/foo"));
    assert_eq!(
        e.message(),
        b"bar",
        "A custom message should be possible still."
    );
}
