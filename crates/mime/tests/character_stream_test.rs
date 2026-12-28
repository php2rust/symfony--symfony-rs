//! CharacterStreamTest.php at symfony/mime v8.2.2. `pack('C*', ...)` is a
//! byte string.
//!
//! Upstream: symfony/mime Tests/CharacterStreamTest.php

use php2rs_rustfony_mime::character_stream::CharacterStream;
use rstest::rstest;

const START: [u8; 6] = [0xd0, 0x94, 0xd0, 0xb6, 0xd0, 0xbe];
const MORE: [u8; 10] = [0xd0, 0xbb, 0xd1, 0x8e, 0xd0, 0xb1, 0xd1, 0x8b, 0xd1, 0x85];

fn stream_with_more() -> CharacterStream {
    let mut stream = CharacterStream::new(&START, None);
    stream.write(&MORE);
    stream
}

#[test]
fn testReadCharactersAreInTact() {
    let mut stream = stream_with_more();
    assert_eq!(Some(vec![0xd0, 0x94]), stream.read(1));
    assert_eq!(Some(vec![0xd0, 0xb6, 0xd0, 0xbe]), stream.read(2));
    assert_eq!(Some(vec![0xd0, 0xbb]), stream.read(1));
    assert_eq!(
        Some(vec![0xd1, 0x8e, 0xd0, 0xb1, 0xd1, 0x8b]),
        stream.read(3)
    );
    assert_eq!(Some(vec![0xd1, 0x85]), stream.read(1));
    assert_eq!(None, stream.read(1));
}

#[test]
fn testCharactersCanBeReadAsByteArrays() {
    let mut stream = stream_with_more();
    assert_eq!(Some(vec![0xd0, 0x94]), stream.read_bytes(1));
    assert_eq!(Some(vec![0xd0, 0xb6, 0xd0, 0xbe]), stream.read_bytes(2));
    assert_eq!(Some(vec![0xd0, 0xbb]), stream.read_bytes(1));
    assert_eq!(
        Some(vec![0xd1, 0x8e, 0xd0, 0xb1, 0xd1, 0x8b]),
        stream.read_bytes(3)
    );
    assert_eq!(Some(vec![0xd1, 0x85]), stream.read_bytes(1));
    assert_eq!(None, stream.read_bytes(1));
}

#[test]
fn testRequestingLargeCharCountPastEndOfStream() {
    let mut stream = CharacterStream::new(&START, None);
    assert_eq!(Some(START.to_vec()), stream.read(100));
    assert_eq!(None, stream.read(1));
}

#[test]
fn testRequestingByteArrayCountPastEndOfStream() {
    let mut stream = CharacterStream::new(&START, None);
    assert_eq!(Some(START.to_vec()), stream.read_bytes(100));
    assert_eq!(None, stream.read_bytes(1));
}

#[test]
fn testPointerOffsetCanBeSet() {
    let mut stream = CharacterStream::new(&START, None);
    assert_eq!(Some(vec![0xd0, 0x94]), stream.read(1));
    stream.set_pointer(0);
    assert_eq!(Some(vec![0xd0, 0x94]), stream.read(1));
    stream.set_pointer(2);
    assert_eq!(Some(vec![0xd0, 0xbe]), stream.read(1));
}

#[test]
fn testAlgorithmWithFixedWidthCharsets() {
    let mut stream = CharacterStream::new(&[0xd1, 0x8d, 0xd0, 0xbb, 0xd0, 0xb0], None);
    assert_eq!(Some(vec![0xd1, 0x8d]), stream.read(1));
    assert_eq!(Some(vec![0xd0, 0xbb]), stream.read(1));
    assert_eq!(Some(vec![0xd0, 0xb0]), stream.read(1));
    assert_eq!(None, stream.read(1));
}

#[rstest]
#[case::invalid_byte_ending_a_read(b"abc?defgh", b"abc\xE9defgh")]
#[case::leading_invalid_byte(b"?abc", b"\x80abc")]
#[case::consecutive_invalid_sequences(b"?????abc", b"\xE9\xE9\xE9\xE9\xE9abc")]
#[case::invalid_bytes_between_valid_characters(b"a??b?c???de", b"a\xE9\xE9b\xE9c\xE9\xE9\xE9de")]
#[case::invalid_bytes_after_a_multibyte_character(
    b"ab\xC3\xA9?cd\xC3\xA9",
    b"ab\xC3\xA9\x80\x80cd\xC3\xA9"
)]
fn testReadReplacesEachInvalidSequenceOnce(
    #[case] expected: &[u8],
    #[case] input: &[u8],
    #[values(1, 2, 3, 4, 100)] length: usize,
) {
    let mut stream = CharacterStream::new(input, None);
    let read: Vec<u8> = std::iter::from_fn(|| stream.read(length))
        .flatten()
        .collect();
    assert_eq!(expected, read);
}
