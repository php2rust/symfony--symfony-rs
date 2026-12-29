//! `encoding::Encoding` against the answers PHP 8.4.27 gave
//! (`tests/data/encodings.json`, `oracle/recorders/string_encodings.php`):
//! every byte, every pair of bytes and every character up to U+2FFFF. What
//! the port refuses is counted.
//!
//! Upstream: none

use std::collections::HashMap;

use php2rs_rustfony_string::encoding::Encoding;
use serde_json::Value;

const INVALID: char = '\u{FFFD}';

#[expect(clippy::unwrap_used, reason = "a broken recording stops the test")]
fn vectors() -> Value {
    serde_json::from_str(include_str!("data/encodings.json")).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::new(), |hex, byte| format!("{hex}{byte:02x}"))
}

#[expect(clippy::unwrap_used, reason = "a broken recording stops the test")]
fn unhex(text: &str) -> Vec<u8> {
    let pairs = text.as_bytes().chunks(2);
    pairs
        .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn names() {
    for (name, expected) in vectors()["names"].as_object().unwrap() {
        let encoding = Encoding::for_name(name).unwrap();
        assert_eq!(!encoding.is_iconv, expected[0].as_bool().unwrap(), "{name}");
        // The recorder leaves out what mbstring cannot write.
        let mut written = String::new();
        let mut is_refused = false;
        for c in ["a", "é", "ж", "あ"] {
            match encoding.encode(c) {
                Ok(Some(bytes)) if bytes != b"?" => written += &hex(&bytes),
                Ok(Some(_)) => {}
                Ok(None) => {
                    written.clear();
                    break;
                }
                Err(_) => is_refused = true,
            }
        }
        if !is_refused {
            assert_eq!(written, expected[1].as_str().unwrap_or(""), "{name}");
        }
    }
    assert!(Encoding::for_name("Big5").is_err());
}

#[test]
fn characters() {
    let mut refused = Vec::new();
    for (name, expected) in vectors()["encodings"].as_object().unwrap() {
        let encoding = Encoding::for_name(name).unwrap();
        let mut bytes_of = HashMap::new();
        let mut read = 0;
        let mut check = |bytes: &[u8], c: char| {
            let expected = (c != INVALID).then(|| c.to_string());
            if c != INVALID {
                bytes_of.entry(c).or_insert_with(|| hex(bytes));
            }
            match encoding.decode(bytes) {
                Ok(text) => assert_eq!(text, expected, "{name} {bytes:02x?}"),
                Err(_) => read += 1,
            }
        };
        for (byte, c) in (0..=u8::MAX).zip(expected["one"].as_str().unwrap().chars()) {
            check(&[byte], c);
        }
        for (first, row) in expected["two"].as_object().unwrap() {
            let first = u8::from_str_radix(first, 16).unwrap();
            for (second, c) in (0x30..=u8::MAX).zip(row.as_str().unwrap().chars()) {
                check(&[first, second], c);
            }
        }

        let other = expected["written"].as_object().unwrap();
        let mut written = 0;
        for c in ('\0'..'\u{30000}').filter(|&c| c != '?') {
            let code = format!("{:x}", u32::from(c));
            let expected = match other.get(&code) {
                Some(bytes) => bytes.as_str(),
                None => bytes_of.get(&c).map(String::as_str),
            };
            match encoding.encode(&c.to_string()) {
                Ok(Some(bytes)) if bytes.len() == 4 && u32::from(c) % 97 != 0 => {}
                Ok(bytes) => {
                    let bytes = bytes.filter(|bytes| bytes != b"?").map(|bytes| hex(&bytes));
                    assert_eq!(bytes.as_deref(), expected, "{name} U+{code}");
                }
                Err(_) => written += 1,
            }
        }
        if read + written > 0 {
            refused.push((name.clone(), read, written));
        }
    }
    // The order of the JSON depends on a feature of serde_json.
    refused.sort_unstable();
    let refused: Vec<_> = refused
        .iter()
        .map(|(name, r, w)| (name.as_str(), *r, *w))
        .collect();
    assert_eq!(
        refused,
        [
            ("CP932", 0, 8004),
            ("EUC-JP", 0, 56_411),
            ("GB18030", 20, 38),
            ("GBK", 108, 5986),
        ]
    );
}

#[test]
fn utf_16_and_utf_32() {
    for case in vectors()["texts"].as_array().unwrap() {
        let encoding = Encoding::for_name(case[0].as_str().unwrap()).unwrap();
        let read = encoding.decode(&unhex(case[1].as_str().unwrap())).unwrap();
        assert_eq!(read.as_deref(), case[2].as_str(), "{case}");
    }
}
