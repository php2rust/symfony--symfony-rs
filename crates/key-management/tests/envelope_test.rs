//! `Envelope`.
//!
//! Upstream: symfony/key-management Tests/EnvelopeTest.php

use php2rs_rustfony_key_management::Envelope;
use php2rs_rustfony_key_management::envelope_format::EnvelopeFormat;
use php2rs_rustfony_key_management::exception::INVALID_ARGUMENT;
use rstest::rstest;

use crate::support::{assert_throws, assert_throws_message};

const IV: [u8; 12] = [b'I'; 12];
const TAG: [u8; 16] = [b'T'; 16];

fn envelope(key_id: &[u8]) -> Envelope {
    Envelope::self_contained(key_id, "wrap", &IV[..], &TAG[..], "ct").unwrap()
}

#[test]
fn testToStringAndFromBytesRoundTrip() {
    let original = Envelope::self_contained(
        "app-key",
        vec![0xaa; 50],
        vec![0xbb; 12],
        vec![0xcc; 16],
        "opaque",
    )
    .unwrap();
    let reparsed = Envelope::from_bytes(original.to_bytes().as_bytes()).unwrap();
    assert_eq!(original.key_id, reparsed.key_id);
    assert_eq!(original.wrapped_dek, reparsed.wrapped_dek);
    assert_eq!(original.format.id(), reparsed.format.id());
    assert_eq!(original.iv, reparsed.iv);
    assert_eq!(original.tag, reparsed.tag);
    assert_eq!(original.ciphertext, reparsed.ciphertext);
}

#[test]
fn testStringableMatchesByteFraming() {
    let envelope = envelope(b"id");
    assert_eq!(
        Some(envelope.to_bytes()),
        php2rs_compatibility_tools::value::Value::new_object(envelope)
            .as_object()
            .unwrap()
            .to_php_string()
    );
}

#[test]
fn testFrameStartsWithVersionByte() {
    assert_eq!(
        EnvelopeFormat::SELF_CONTAINED_ID,
        envelope(b"id").to_bytes().as_bytes()[0]
    );
}

#[test]
fn testFromBytesRejectsMalformedFrames() {
    let valid = Envelope::self_contained(
        "app",
        vec![0xaa; 32],
        vec![0xbb; 12],
        vec![0xcc; 16],
        "data",
    )
    .unwrap()
    .to_bytes();
    let valid = valid.as_bytes();
    for malformed in [
        Vec::new(),
        [b"\xFF", &valid[1..]].concat(),
        valid[..2].to_vec(),
        valid[..5].to_vec(),
        valid[..1 + 2 + 3 + 2 + 10].to_vec(),
        valid[..valid.len() - 5].to_vec(),
    ] {
        assert_throws(INVALID_ARGUMENT, Envelope::from_bytes(&malformed));
    }
}

#[test]
fn testKeyIdLongerThan65535BytesIsRejected() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "\"key id\" is too long",
        Envelope::self_contained(vec![b'a'; 65536], "wrap", &IV[..], &TAG[..], "ct"),
    );
}

#[test]
fn testKeyIdAtTheBoundaryIsAccepted() {
    let bytes = envelope(&vec![b'a'; 65535]).to_bytes();
    let key_id = Envelope::from_bytes(bytes.as_bytes()).unwrap().key_id;
    assert_eq!(65535, key_id.unwrap().len());
}

#[rstest]
#[case::short_iv("iv", 11, 16)]
#[case::long_iv("iv", 13, 16)]
#[case::short_tag("tag", 12, 15)]
#[case::long_tag("tag", 12, 17)]
fn testSelfContainedRejectsAnIvOrTagOfTheWrongLength(
    #[case] field: &str,
    #[case] iv: usize,
    #[case] tag: usize,
) {
    assert_throws_message(
        INVALID_ARGUMENT,
        &format!("Envelope \"{field}\" must be"),
        Envelope::self_contained("app", "wrap", vec![b'I'; iv], vec![b'T'; tag], "ct"),
    );
}

#[rstest]
#[case::short_iv("iv", 11, 16)]
#[case::long_iv("iv", 13, 16)]
#[case::short_tag("tag", 12, 15)]
#[case::long_tag("tag", 12, 17)]
fn testReferencingRejectsAnIvOrTagOfTheWrongLength(
    #[case] field: &str,
    #[case] iv: usize,
    #[case] tag: usize,
) {
    assert_throws_message(
        INVALID_ARGUMENT,
        &format!("Envelope \"{field}\" must be"),
        Envelope::referencing("ref", vec![b'I'; iv], vec![b'T'; tag], "ct", vec![b'S'; 32]),
    );
}
