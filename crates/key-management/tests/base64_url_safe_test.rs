//! The URL-safe base64 of keys in a DSN.
//!
//! Upstream: symfony/key-management Tests/Base64UrlSafeTest.php

use php2rs_compatibility_tools::value::base64;
use php2rs_rustfony_key_management::base64_url_safe::{decode, encode};
use rstest::rstest;

use crate::support::random;

const BYTES: &[u8] = b"\xFB\xFF\xFE\x00";

#[test]
fn testEncodingUsesTheUrlSafeAlphabetAndNoPadding() {
    assert_eq!("+//+AA==", base64::encode(BYTES));
    assert_eq!("-__-AA", encode(BYTES));
}

#[test]
fn testEmptyInputRoundTrips() {
    assert_eq!("", encode(b""));
    assert_eq!(Some(Vec::new()), decode(b""));
}

#[rstest]
#[case::one_byte(1)]
#[case::two_bytes(2)]
#[case::three_bytes(3)]
#[case::a_key(32)]
#[case::a_wrapped_key(184)]
fn testBinaryRoundTripsWhateverThePaddingWouldHaveBeen(#[case] length: usize) {
    let bytes = random(length);
    let encoded = encode(&bytes);
    assert!(!encoded.contains('='));
    assert_eq!(Some(bytes), decode(encoded.as_bytes()));
}

#[rstest]
#[case::url_safe_unpadded("-__-AA")]
#[case::url_safe_padded("-__-AA==")]
#[case::standard_padded("+//+AA==")]
#[case::standard_unpadded("+//+AA")]
fn testDecodingAcceptsBothAlphabetsPaddedOrNot(#[case] encoded: &str) {
    assert_eq!(Some(BYTES.to_vec()), decode(encoded.as_bytes()));
}

#[rstest]
#[case::a_comma(b"-__,AA")]
#[case::a_quote(b"-__'AA")]
#[case::a_non_ascii_byte(b"-__\xC3\xA9AA")]
fn testDecodingRejectsWhatIsNotBase64(#[case] invalid: &[u8]) {
    assert_eq!(None, decode(invalid));
}

#[test]
fn testWhitespaceIsTolerated() {
    assert_eq!(Some(BYTES.to_vec()), decode(b"-__-\n AA"));
}
