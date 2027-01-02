//! RawMessageTest.php at symfony/mime v8.2.3. `provideMessages()` is
//! [`messages`]: an `ArrayObject` and an array are lists of chunks, a
//! generator an iterator. testSerialization uses
//! `php2rs_rustfony_mime::serialization`.
//!
//! Upstream: symfony/mime Tests/RawMessageTest.php

use php2rs_rustfony_mime::raw_message::RawMessage;
use php2rs_rustfony_mime::serialization::{serialize_message, unserialize_message};
use php2rs_rustfony_mime::stream::Stream;
use php2rs_rustfony_mime::{AnyMessage, Class};
use rstest::rstest;

use crate::common::{failing_stream, stalled_stream};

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

#[test]
fn testSerialization() {
    let reread = |message: &RawMessage| {
        let mut message = AnyMessage::Raw(message.clone());
        let message = unserialize_message(&serialize_message(&mut message).unwrap())
            .unwrap()
            .unwrap();
        String::from_utf8(message.to_string().unwrap()).unwrap()
    };
    for (name, message, support_reuse) in messages() {
        assert_eq!("some string", reread(&message), "{name}");

        if support_reuse {
            // calling methods more than once work
            assert_eq!("some string", reread(&message), "{name}");
        }
    }
}

#[test]
fn testDestructingACloneKeepsTheResourceOfTheOriginal() {
    let handle = Stream::memory("Subject: raw\r\n\r\nbody\r\n");

    let message = RawMessage::new(handle);
    let clone = message.cloned().unwrap();
    assert_eq!("Subject: raw\r\n\r\nbody\r\n", joined(&clone));
    drop(clone);

    assert_eq!("Subject: raw\r\n\r\nbody\r\n", joined(&message));
    assert_eq!("Subject: raw\r\n\r\nbody\r\n", string(&message));
}

#[test]
fn testDestructingACloneKeepsTheStreamOfAConsumedGenerator() {
    let message = RawMessage::from_generator(
        ["some ", "string"]
            .into_iter()
            .map(|s| s.as_bytes().to_vec()),
    );
    assert_eq!("some string", joined(&message));

    drop(message.cloned().unwrap());

    assert_eq!("some string", string(&message));
}

#[rstest]
#[case::to_string(false)]
#[case::to_iterable(true)]
fn testStalledStreamIsNotTreatedAsEndOfMessage(#[case] stream: bool) {
    let message = RawMessage::new(stalled_stream());

    let error = if stream {
        message.to_iterable().unwrap_err()
    } else {
        message.to_string().unwrap_err()
    };
    assert_eq!(Class::Runtime, error.class());
}

#[test]
fn testIterationRejectsFailedStreamRead() {
    let error = RawMessage::new(failing_stream()).to_iterable().unwrap_err();
    assert_eq!(Class::Runtime, error.class());
}

#[test]
fn testSerializationRejectsFailedStreamRead() {
    let mut message = AnyMessage::Raw(RawMessage::new(failing_stream()));
    let error = serialize_message(&mut message).unwrap_err();
    assert_eq!(Class::Runtime, error.class());
}

fn assert_clone_fails(stream: Stream) {
    let error = RawMessage::new(stream).cloned().unwrap_err();
    assert_eq!(Class::Runtime, error.class());
    assert_eq!("Unable to copy the raw message stream.", error.message());
}

#[test]
fn testCloneRejectsStalledStream() {
    assert_clone_fails(stalled_stream());
}

#[test]
fn testCloneRejectsFailedStreamCopy() {
    assert_clone_fails(failing_stream());
}

#[test]
fn testCloneCopiesTheWholeStreamOfAFile() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/raw_message_test.rs");
    let message = RawMessage::new(Stream::seekable(std::fs::File::open(file).unwrap()));

    let clone = message.cloned().unwrap();
    assert_eq!(std::fs::read(file).unwrap(), clone.to_string().unwrap());
}
