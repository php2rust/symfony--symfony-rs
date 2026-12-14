//! CharacterStreamTest.php at symfony/mime v8.1.10. `pack('C*', ...)` is a
//! byte string.
//!
//! Upstream: symfony/mime Tests/CharacterStreamTest.php

use symfony_mime::character_stream::CharacterStream;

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
