//! Rfc2231EncoderTest.php at symfony/mime v8.2.2. The samples of
//! testEncodingAndDecodingSamples are upstream's Fixtures/samples/charsets
//! (tests/fixtures/samples/charsets).
//!
//! Upstream: symfony/mime Tests/Encoder/Rfc2231EncoderTest.php

use std::fs;

use php2rs_compatibility_tools::value::url::urldecode;
use php2rs_rustfony_mime::encoder::{EncoderInterface, Rfc2231Encoder};

use crate::common::fixtures;

/// `/^[\x21\x23-\x27\x2A\x2B\x2D\x2E\x30-\x39\x41-\x5A\x5E-\x7E]+$/D`.
fn is_rfc2045_token(line: &[u8]) -> bool {
    !line.is_empty()
        && line.iter().all(|&b| {
            matches!(b, 0x21 | 0x23..=0x27 | 0x2A | 0x2B | 0x2D | 0x2E | 0x30..=0x39 | 0x41..=0x5A | 0x5E..=0x7E)
        })
}

fn lines(encoded: &[u8]) -> Vec<&[u8]> {
    let mut lines = Vec::new();
    let mut rest = encoded;
    while let Some(at) = rest.windows(2).position(|w| w == b"\r\n") {
        lines.push(&rest[..at]);
        rest = &rest[at + 2..];
    }
    lines.push(rest);
    lines
}

fn assert_tokens(string: &[u8]) {
    let encoded = Rfc2231Encoder
        .encode_string(string, Some("utf-8"), 0, 0)
        .unwrap();
    for line in lines(&encoded) {
        assert!(
            is_rfc2045_token(line),
            "Encoder should always return a valid RFC 2045 token."
        );
    }
}

#[test]
fn testEncodingAsciiCharactersProducesValidToken() {
    let string: Vec<u8> = (0x00..=0x7f).collect();
    assert_tokens(&string);
}

#[test]
fn testEncodingNonAsciiCharactersProducesValidToken() {
    let string: Vec<u8> = (0x80..=0xff).collect();
    assert_tokens(&string);
}

#[test]
fn testMaximumLineLengthCanBeSet() {
    let encoded = Rfc2231Encoder
        .encode_string(&[b'a'; 200], Some("utf-8"), 0, 75)
        .unwrap();

    // 72 here and not 75 as we read 4 chars at a time
    assert_eq!(
        format!(
            "{}\r\n{}\r\n{}",
            "a".repeat(72),
            "a".repeat(72),
            "a".repeat(56)
        )
        .into_bytes(),
        encoded,
        "Lines should be wrapped at each 72 characters"
    );
}

#[test]
fn testFirstLineCanHaveShorterLength() {
    let encoded = Rfc2231Encoder
        .encode_string(&[b'a'; 200], Some("utf-8"), 24, 72)
        .unwrap();

    assert_eq!(
        format!(
            "{}\r\n{}\r\n{}\r\n{}",
            "a".repeat(48),
            "a".repeat(72),
            "a".repeat(72),
            "a".repeat(8)
        )
        .into_bytes(),
        encoded,
        "First line should be 24 bytes shorter than the others."
    );
}

#[test]
fn testEncodingAndDecodingSamples() {
    let dir = std::path::PathBuf::from(format!("{}/samples/charsets", fixtures()));
    let mut checked = 0;
    for encoding in fs::read_dir(&dir).unwrap() {
        let encoding = encoding.unwrap();
        let name = encoding.file_name().into_string().unwrap();
        if name.starts_with('.') || !encoding.path().is_dir() {
            continue;
        }
        for sample in fs::read_dir(encoding.path()).unwrap() {
            let sample = sample.unwrap();
            if sample.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let text = fs::read(sample.path()).unwrap();
            let encoded = Rfc2231Encoder
                .encode_string(&text, Some(&name), 0, 0)
                .unwrap();
            assert_eq!(
                urldecode(&lines(&encoded).concat()),
                text,
                "Encoded string should decode back to original string for sample {}",
                sample.path().display()
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no sample in {}", dir.display());
}

#[test]
fn testInvalidUtf8IsEncodedOnce() {
    let encoded = Rfc2231Encoder
        .encode_string(&[&[0xe9; 100][..], b"ab"].concat(), Some("utf-8"), 0, 0)
        .unwrap();
    let encoded = String::from_utf8(encoded).unwrap().replace("\r\n", "");
    assert_eq!(format!("{}ab", "%3F".repeat(100)), encoded);
}
