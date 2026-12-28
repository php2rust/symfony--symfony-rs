//! Upstream: symfony/intl Tests/Data/Util/RingBufferTest.php

use php2rs_rustfony_intl::Error;
use php2rs_rustfony_intl::data::util::ring_buffer::RingBuffer;

fn set_up() -> RingBuffer<&'static str> {
    RingBuffer::new(2)
}

#[test]
fn testWriteWithinBuffer() {
    let mut buffer = set_up();
    buffer.set("0", "foo");
    buffer.set("bar", "baz");

    assert!(buffer.contains("0"));
    assert!(buffer.contains("bar"));
    assert_eq!(Ok("foo"), buffer.get("0"));
    assert_eq!(Ok("baz"), buffer.get("bar"));
}

#[test]
fn testWritePastBuffer() {
    let mut buffer = set_up();
    buffer.set("0", "foo");
    buffer.set("bar", "baz");
    buffer.set("2", "bam");

    assert!(buffer.contains("bar"));
    assert!(buffer.contains("2"));
    assert_eq!(Ok("baz"), buffer.get("bar"));
    assert_eq!(Ok("bam"), buffer.get("2"));
}

#[test]
fn testReadNonExistingFails() {
    let buffer = set_up();
    assert!(matches!(buffer.get("foo"), Err(Error::OutOfBounds(_))));
}

#[test]
fn testQueryNonExisting() {
    let buffer = set_up();
    assert!(!buffer.contains("foo"));
}

#[test]
fn testUnsetNonExistingSucceeds() {
    let mut buffer = set_up();
    buffer.unset("foo");
    assert!(!buffer.contains("foo"));
}

#[test]
fn testReadOverwrittenFails() {
    let mut buffer = set_up();
    buffer.set("0", "foo");
    buffer.set("bar", "baz");
    buffer.set("2", "bam");
    assert!(matches!(buffer.get("0"), Err(Error::OutOfBounds(_))));
}

#[test]
fn testQueryOverwritten() {
    let buffer = set_up();
    assert!(!buffer.contains("0"));
}

#[test]
fn testUnsetOverwrittenSucceeds() {
    let mut buffer = set_up();
    buffer.set("0", "foo");
    buffer.set("bar", "baz");
    buffer.set("2", "bam");
    buffer.unset("0");
    assert!(!buffer.contains("0"));
}
