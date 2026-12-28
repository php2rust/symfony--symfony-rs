//! Upstream: symfony/messenger Tests/Stamp/TrustStampTest.php

use std::sync::Arc;

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::stamp::{ReceivedStamp, Stamp, TrustStamp};

use crate::support::{assert_unserializable, std_class};

fn received() -> Stamp {
    Arc::new(ReceivedStamp::new("async"))
}

fn is_envelope_trusted(stamps: Vec<Stamp>) -> bool {
    TrustStamp::is_envelope_trusted(&Envelope::new(std_class(), stamps))
}

#[test]
fn testTrusted() {
    assert!(TrustStamp::trusted().is_trusted());
}

#[test]
fn testUntrusted() {
    assert!(!TrustStamp::untrusted().is_trusted());
}

#[test]
fn testAnUnserializedStampIsNotTrusted() {
    let stamp = assert_unserializable(TrustStamp::trusted());

    assert!(!stamp.downcast_ref::<TrustStamp>().unwrap().is_trusted());
}

#[cfg(feature = "serializer")]
#[test]
fn testADenormalizedStampIsNotTrusted() {
    use php2rs_compatibility_tools::value::{PhpArray, Value};
    use php2rs_rustfony_messenger::transport::serialization::stamp_models;
    use symfony_serializer::normalizer::{
        DenormalizerInterface as _, ObjectNormalizer, ObjectNormalizerArgs,
    };

    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap();
    let data = Value::Array(PhpArray::new());
    let stamp = normalizer
        .denormalize(data, TrustStamp::CLASS, None, &PhpArray::new())
        .unwrap();

    let stamp = stamp_models::from_object(stamp.as_object().unwrap())
        .unwrap()
        .unwrap();
    assert!(
        !php2rs_rustfony_messenger::stamp::stamp_as::<TrustStamp>(&stamp)
            .unwrap()
            .is_trusted()
    );
}

#[test]
fn testAnEnvelopeDispatchedInThisProcessIsTrusted() {
    assert!(is_envelope_trusted(vec![]));
}

#[test]
fn testAReceivedEnvelopeIsNotTrusted() {
    assert!(!is_envelope_trusted(vec![received()]));
}

#[test]
fn testTheLastTrustStampDecides() {
    let trusted = || Arc::new(TrustStamp::trusted());
    let untrusted = || Arc::new(TrustStamp::untrusted());

    assert!(is_envelope_trusted(vec![
        received(),
        untrusted(),
        trusted()
    ]));
    assert!(!is_envelope_trusted(vec![trusted(), untrusted()]));
}
