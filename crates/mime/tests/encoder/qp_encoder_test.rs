//! QpEncoderTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Encoder/QpEncoderTest.php

use php2rs_rustfony_mime::encoder::{EncoderInterface, QpEncoder};

fn encode(input: &[u8]) -> Vec<u8> {
    QpEncoder.encode_string(input, Some("utf-8"), 0, 0).unwrap()
}

#[test]
fn testPermittedCharactersAreNotEncoded() {
    for ordinal in (33..=60).chain(62..=126u8) {
        assert_eq!(vec![ordinal], encode(&[ordinal]));
    }
}

#[test]
fn testWhiteSpaceAtLineEndingIsEncoded() {
    // HT
    assert_eq!(b"a\t=09\r\nb".to_vec(), encode(b"a\t\t\r\nb"));

    // SPACE
    assert_eq!(b"a =20\r\nb".to_vec(), encode(b"a  \r\nb"));
}

#[test]
fn testCRLFIsLeftAlone() {
    let string = b"a\r\nb\r\nc\r\n";
    assert_eq!(string.to_vec(), encode(string));
}

/// `str_repeat('a', $length)` with `=\r\n` before each index of `breaks`.
fn wrapped(length: usize, breaks: &[usize]) -> Vec<u8> {
    let mut output = Vec::new();
    for i in 0..length {
        if breaks.contains(&i) {
            output.extend_from_slice(b"=\r\n");
        }
        output.push(b'a');
    }
    output
}

#[test]
fn testLinesLongerThan76CharactersAreSoftBroken() {
    // we read 4 chars at a time (max is 75)
    assert_eq!(wrapped(140, &[18 * 4]), encode(&[b'a'; 140]));
}

#[test]
fn testMaxLineLengthCanBeSpecified() {
    // we read 4 chars at a time (max is 53)
    assert_eq!(
        wrapped(100, &[13 * 4]),
        QpEncoder
            .encode_string(&[b'a'; 100], Some("utf-8"), 0, 54)
            .unwrap()
    );
}

#[test]
fn testBytesBelowPermittedRangeAreEncoded() {
    for ordinal in 0..=32u8 {
        assert_eq!(format!("={ordinal:02X}").into_bytes(), encode(&[ordinal]));
    }
}

#[test]
fn testDecimalByte61IsEncoded() {
    assert_eq!(b"=3D".to_vec(), encode(b"="));
}

#[test]
fn testBytesAbovePermittedRangeAreEncoded() {
    for ordinal in 127..=255u8 {
        assert_eq!(
            format!("={ordinal:02X}").into_bytes(),
            QpEncoder
                .encode_string(&[ordinal], Some("iso-8859-1"), 0, 0)
                .unwrap()
        );
    }
}

#[test]
fn testFirstLineLengthCanBeDifferent() {
    // we read 4 chars at a time (max is 54 for the first line and 75 for
    // the second one)
    assert_eq!(
        wrapped(140, &[13 * 4, 13 * 4 + 18 * 4]),
        QpEncoder
            .encode_string(&[b'a'; 140], Some("utf-8"), 22, 0)
            .unwrap(),
        "First line should start at offset 22 so can only have max length 54"
    );
}

#[test]
fn testTextIsPreWrapped() {
    let line = "a".repeat(70);
    let input = format!("{line}\r\n{line}\r\n{line}");
    assert_eq!(input.as_bytes(), encode(input.as_bytes()));
}

#[test]
fn testInvalidUtf8IsEncodedOnce() {
    let encoded = encode(&[&[0xe9; 100][..], b"ab"].concat());
    let encoded = String::from_utf8(encoded).unwrap().replace("=\r\n", "");
    assert_eq!(format!("{}ab", "?".repeat(100)), encoded);
}
