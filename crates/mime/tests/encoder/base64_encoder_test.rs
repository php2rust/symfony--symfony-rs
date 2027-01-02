//! Base64EncoderTest.php at symfony/mime v8.2.3. `random_int()` in
//! testPadLength is a fixed linear congruential sequence here, so a
//! failure can be repeated.
//!
//! Upstream: symfony/mime Tests/Encoder/Base64EncoderTest.php

use php2rs_rustfony_mime::encoder::{Base64Encoder, EncoderInterface};

fn encode(input: &[u8]) -> String {
    String::from_utf8(
        Base64Encoder
            .encode_string(input, Some("utf-8"), 0, 0)
            .unwrap(),
    )
    .unwrap()
}

const INPUT: &str = concat!(
    "abcdefghijklmnopqrstuvwxyz",
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    "1234567890",
    "abcdefghijklmnopqrstuvwxyz",
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    "1234567890",
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
);

#[test]
fn testInputOutputRatioIs3to4Bytes() {
    assert_eq!(
        "MTIz",
        encode(b"123"),
        "3 bytes of input should yield 4 bytes of output"
    );
    assert_eq!(
        "MTIzNDU2",
        encode(b"123456"),
        "6 bytes in input should yield 8 bytes of output"
    );
    assert_eq!(
        "MTIzNDU2Nzg5",
        encode(b"123456789"),
        "%s: 9 bytes in input should yield 12 bytes of output"
    );
}

/// `random_int(0, 255)`, from a fixed seed.
struct Bytes(u32);

impl Bytes {
    fn next(&mut self) -> u8 {
        self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (self.0 >> 16).to_le_bytes()[0]
    }
}

fn matches(encoded: &str, chars: usize, padding: usize) -> bool {
    encoded.len() == chars + padding
        && encoded[..chars]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'/' || b == b'+')
        && encoded[chars..].bytes().all(|b| b == b'=')
}

#[test]
fn testPadLength() {
    let mut random = Bytes(2026);
    for _ in 0..30 {
        let input = [random.next()];
        assert!(
            matches(&encode(&input), 2, 2),
            "A single byte should have 2 bytes of padding"
        );
    }

    for _ in 0..30 {
        let input = [random.next(), random.next()];
        assert!(
            matches(&encode(&input), 3, 1),
            "Two bytes should have 1 byte of padding"
        );
    }

    for _ in 0..30 {
        let input = [random.next(), random.next(), random.next()];
        assert!(
            matches(&encode(&input), 4, 0),
            "Three bytes should have no padding"
        );
    }
}

#[test]
fn testMaximumLineLengthIs76Characters() {
    let output = concat!(
        "YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXpBQk",
        "NERUZHSElKS0xNTk9QUVJTVFVWV1hZWjEyMzQ1\r\n",
        "Njc4OTBhYmNkZWZnaGlqa2xtbm9wcXJzdHV2d3",
        "h5ekFCQ0RFRkdISUpLTE1OT1BRUlNUVVZXWFla\r\n",
        "MTIzNDU2Nzg5MEFCQ0RFRkdISUpLTE1OT1BRUl",
        "NUVVZXWFla",
    );

    assert_eq!(
        output,
        encode(INPUT.as_bytes()),
        "Lines should be no more than 76 characters"
    );
}

#[test]
fn testMaximumLineLengthCanBeSpecified() {
    let output = concat!(
        "YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXpBQk",
        "NERUZHSElKS0\r\n",
        "xNTk9QUVJTVFVWV1hZWjEyMzQ1Njc4OTBhYmNk",
        "ZWZnaGlqa2xt\r\n",
        "bm9wcXJzdHV2d3h5ekFCQ0RFRkdISUpLTE1OT1",
        "BRUlNUVVZXWF\r\n",
        "laMTIzNDU2Nzg5MEFCQ0RFRkdISUpLTE1OT1BR",
        "UlNUVVZXWFla",
    );

    let encoded = Base64Encoder
        .encode_string(INPUT.as_bytes(), Some("utf-8"), 0, 50)
        .unwrap();
    assert_eq!(
        output.as_bytes(),
        encoded,
        "Lines should be no more than 100 characters"
    );
}

#[test]
fn testFirstLineLengthCanBeDifferent() {
    let output = concat!(
        "YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXpBQk",
        "NERUZHSElKS0xNTk9QU\r\n",
        "VJTVFVWV1hZWjEyMzQ1Njc4OTBhYmNkZWZnaGl",
        "qa2xtbm9wcXJzdHV2d3h5ekFCQ0RFRkdISUpLT\r\n",
        "E1OT1BRUlNUVVZXWFlaMTIzNDU2Nzg5MEFCQ0R",
        "FRkdISUpLTE1OT1BRUlNUVVZXWFla",
    );

    let encoded = Base64Encoder
        .encode_string(INPUT.as_bytes(), Some("utf-8"), 19, 0)
        .unwrap();
    assert_eq!(
        output.as_bytes(),
        encoded,
        "First line offset is 19 so first line should be 57 chars long"
    );
}
