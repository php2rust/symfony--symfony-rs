//! RawMessageTest.php at symfony/mime v8.1.10. `provideMessages()` is
//! [`messages`]: an `ArrayObject` and an array are lists of chunks, a
//! generator an iterator. testSerialization waits for PHP serialization
//! of messages.
//!
//! Upstream: symfony/mime Tests/RawMessageTest.php

use symfony_mime::raw_message::RawMessage;
use symfony_mime::stream::Stream;

/// `provideMessages()`: the message, and whether it can be read again.
fn messages() -> Vec<(&'static str, RawMessage, bool)> {
    vec![
        ("string", RawMessage::new("some string"), true),
        (
            "traversable",
            RawMessage::from_chunks(["some", " ", "string"]),
            true,
        ),
        (
            "array",
            RawMessage::from_chunks(["some", " ", "string"]),
            true,
        ),
        (
            "generator",
            RawMessage::from_generator(
                ["some", " ", "string"]
                    .into_iter()
                    .map(|s| s.as_bytes().to_vec()),
            ),
            false,
        ),
    ]
}

fn joined(message: &RawMessage) -> String {
    String::from_utf8(message.to_iterable().unwrap().concat()).unwrap()
}

fn string(message: &RawMessage) -> String {
    String::from_utf8(message.to_string().unwrap()).unwrap()
}

#[test]
fn testToString() {
    for (case, message, support_reuse) in messages() {
        assert_eq!("some string", string(&message), "{case}");
        assert_eq!("some string", joined(&message), "{case}");

        if support_reuse {
            // calling methods more than once work
            assert_eq!("some string", string(&message), "{case}");
            assert_eq!("some string", joined(&message), "{case}");
        }
    }
}

#[test]
fn testToIterable() {
    for (case, message, support_reuse) in messages() {
        assert_eq!("some string", joined(&message), "{case}");

        if support_reuse {
            // calling methods more than once work
            assert_eq!("some string", joined(&message), "{case}");
        }
    }
}

#[test]
fn testToIterableLegacy() {
    for (case, message, support_reuse) in messages() {
        assert_eq!("some string", joined(&message), "{case}");

        if !support_reuse {
            let error = message.to_iterable().unwrap_err();
            assert!(error.is_a("LogicException"), "{case}");
        }
    }
}

#[test]
fn testToIterableOnResourceRewindsAndYieldsLines() {
    let handle = Stream::memory("line1\nline2\nline3\n");

    let message = RawMessage::new(handle);
    assert_eq!("line1\nline2\nline3\n", joined(&message));
}

#[test]
fn testToIterableOnResourceYieldsAFinalFalsyLine() {
    let handle = Stream::memory("line1\n0");

    let message = RawMessage::new(handle);
    assert_eq!("line1\n0", joined(&message));
}

#[test]
fn testDestructClosesResource() {
    let handle = Stream::memory("");

    let message = RawMessage::new(handle.clone());
    drop(message);

    assert!(handle.is_closed());
}
