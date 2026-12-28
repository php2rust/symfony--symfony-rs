//! `EnvelopeFormat`.
//!
//! Upstream: symfony/key-management Tests/EnvelopeFormatTest.php

use php2rs_rustfony_key_management::Envelope;
use php2rs_rustfony_key_management::envelope_format::EnvelopeFormat;
use php2rs_rustfony_key_management::exception::INVALID_ARGUMENT;
use rstest::rstest;

use crate::support::{assert_throws, assert_throws_message};

fn envelope_for(format: EnvelopeFormat) -> Envelope {
    let iv = vec![0xbb; EnvelopeFormat::IV_BYTES];
    let tag = vec![0xcc; EnvelopeFormat::TAG_BYTES];
    match format {
        EnvelopeFormat::Stored => {
            Envelope::referencing(vec![0x11; 16], iv, tag, "opaque", vec![0xdd; 32])
        }
        EnvelopeFormat::SelfContained => {
            Envelope::self_contained("app-key", vec![0xaa; 50], iv, tag, "opaque")
        }
    }
    .unwrap()
}

#[test]
fn testEachShippedIdResolvesToItsFormat() {
    assert_eq!(
        EnvelopeFormat::SelfContained,
        EnvelopeFormat::from_id(EnvelopeFormat::SELF_CONTAINED_ID.into()).unwrap()
    );
    assert_eq!(
        EnvelopeFormat::Stored,
        EnvelopeFormat::from_id(EnvelopeFormat::STORED_ID.into()).unwrap()
    );
}

#[test]
fn testAnUnknownIdIsRejected() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "Unsupported envelope format (id 0x2a).",
        EnvelopeFormat::from_id(42),
    );
}

#[test]
fn testTheTwoShippedFormatsDoNotShareAnId() {
    assert_ne!(EnvelopeFormat::SELF_CONTAINED_ID, EnvelopeFormat::STORED_ID);
}

#[rstest]
#[case::self_contained(EnvelopeFormat::SelfContained)]
#[case::stored(EnvelopeFormat::Stored)]
fn testTheFrameStartsWithTheFormatId(#[case] format: EnvelopeFormat) {
    assert_eq!(format.id(), envelope_for(format).to_bytes().as_bytes()[0]);
}

#[rstest]
#[case::self_contained(EnvelopeFormat::SelfContained)]
#[case::stored(EnvelopeFormat::Stored)]
fn testAFrameRoundTripsThroughTheFormatThatWroteIt(#[case] format: EnvelopeFormat) {
    let original = envelope_for(format);
    let reparsed = Envelope::from_bytes(original.to_bytes().as_bytes()).unwrap();
    assert_eq!(format.id(), reparsed.format.id());
    assert_eq!(original, reparsed);
}

#[rstest]
#[case::self_contained(EnvelopeFormat::SelfContained)]
#[case::stored(EnvelopeFormat::Stored)]
fn testParsingAFrameWithAnotherIdIsRejected(#[case] format: EnvelopeFormat) {
    let mut bytes = envelope_for(format).to_bytes().as_bytes().to_vec();
    bytes[0] = 0x2a;
    assert_throws(INVALID_ARGUMENT, format.parse(&bytes));
}

#[test]
fn testAStoredFrameCarriesOnlyItsReference() {
    let envelope = envelope_for(EnvelopeFormat::Stored);
    assert_eq!(None, envelope.key_id);
    assert_eq!(None, envelope.wrapped_dek);
    assert_eq!(&[0x11; 16], envelope.reference.unwrap().as_bytes());
}

#[test]
fn testAStoredFrameIsShorterThanASelfContainedOne() {
    let stored = envelope_for(EnvelopeFormat::Stored).to_bytes().len();
    let self_contained = envelope_for(EnvelopeFormat::SelfContained).to_bytes().len();
    assert!(stored < self_contained);
}

#[test]
fn testTheReferenceLengthFieldIsEnforced() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "\"data key reference\" is too long",
        Envelope::referencing(
            vec![b'r'; 65536],
            vec![b'I'; 12],
            vec![b'T'; 16],
            "ct",
            vec![b'S'; 32],
        ),
    );
}

#[rstest]
#[case::truncated_length_field(2)]
#[case::reference_truncated(1 + 2 + 8)]
#[case::missing_iv_and_tag(1 + 2 + 16 + 20)]
fn testAMalformedStoredFrameIsRejected(#[case] length: usize) {
    let valid = envelope_for(EnvelopeFormat::Stored).to_bytes();
    assert_throws(
        INVALID_ARGUMENT,
        Envelope::from_bytes(&valid.as_bytes()[..length]),
    );
}
