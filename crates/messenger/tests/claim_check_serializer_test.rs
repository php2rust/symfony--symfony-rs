//! Upstream: symfony/messenger Tests/Transport/Serialization/ClaimCheckSerializerTest.php

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, json, php_array};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{Result, Throwable, ThrowableInterface as _};
use php2rs_rustfony_messenger::stamp::{BusNameStamp, DelayStamp, RedeliveryStamp, TrustStamp};
use php2rs_rustfony_messenger::transport::serialization::{
    ClaimCheckPool, ClaimCheckSerializer, MessageTypeAwareSerializerInterface as _, PhpSerializer,
    Serializer, SerializerInterface, SigningSerializer,
};

use crate::php_serializer_test::{decoding_failure, dummy_message, load_fixtures};
use crate::support::{DUMMY_MESSAGE, StubSerializer, envelopes_equal};

const HEADER: &str = "X-Symfony-Messenger-Claim-Check";
const TYPE_HEADER: &str = "X-Symfony-Messenger-Claim-Check-Type";
const BUS_HEADER: &str = "X-Symfony-Messenger-Claim-Check-Bus";
const NOT_FOUND: &str = "Symfony\\Component\\Messenger\\Exception\\ClaimCheckNotFoundException";
const STORAGE: &str = "Symfony\\Component\\Messenger\\Exception\\ClaimCheckStorageException";

/// `createCachePool($values)`.
#[derive(Default)]
pub(crate) struct Pool {
    values: Mutex<BTreeMap<String, Value>>,
}

impl Pool {
    pub(crate) fn new() -> Arc<Self> {
        Arc::default()
    }

    /// `$values[$id] ?? null`.
    fn value(&self, id: &str) -> Option<Value> {
        self.values.lock().unwrap().get(id).cloned()
    }

    pub(crate) fn len(&self) -> usize {
        self.values.lock().unwrap().len()
    }

    /// `$claims = $values; $values = [];`.
    pub(crate) fn take(&self) -> BTreeMap<String, Value> {
        std::mem::take(&mut self.values.lock().unwrap())
    }

    /// `$values = $claims;`.
    pub(crate) fn restore(&self, claims: BTreeMap<String, Value>) {
        *self.values.lock().unwrap() = claims;
    }
}

impl ClaimCheckPool for Pool {
    fn claim(&self, id: &str) -> Result<Option<Value>> {
        Ok(self.value(id))
    }

    fn store(&self, id: &str, data: Value) -> Result<bool> {
        self.values.lock().unwrap().insert(id.to_owned(), data);
        Ok(true)
    }

    fn remove(&self, id: &str) -> Result<bool> {
        self.values.lock().unwrap().remove(id);
        Ok(true)
    }
}

/// The pool stubs whose `save()` or `deleteItem()` fails.
struct FailingPool {
    saves: bool,
    cleanup: fn() -> Result<bool>,
}

impl ClaimCheckPool for FailingPool {
    fn claim(&self, _id: &str) -> Result<Option<Value>> {
        panic!("isHit() was not expected to be called")
    }

    fn store(&self, _id: &str, _data: Value) -> Result<bool> {
        Ok(self.saves)
    }

    fn remove(&self, _id: &str) -> Result<bool> {
        (self.cleanup)()
    }
}

/// A pool that must not be used.
struct NeverPool;

impl ClaimCheckPool for NeverPool {
    fn claim(&self, _id: &str) -> Result<Option<Value>> {
        panic!("getItem() was not expected to be called")
    }

    fn store(&self, _id: &str, _data: Value) -> Result<bool> {
        panic!("getItem() was not expected to be called")
    }

    fn remove(&self, _id: &str) -> Result<bool> {
        panic!("deleteItem() was not expected to be called")
    }
}

fn php_serializer() -> Arc<dyn SerializerInterface> {
    load_fixtures();
    Arc::new(PhpSerializer::new())
}

/// `new Serializer()`, on messages that both serializers know.
fn json_serializer() -> Arc<dyn SerializerInterface> {
    crate::signing_serializer_test::load();
    std::sync::LazyLock::force(&crate::serializer_test::DUMMY);
    Arc::new(Serializer::create().unwrap())
}

fn claim_check(
    inner: Arc<dyn SerializerInterface>,
    pool: &Arc<Pool>,
    max_size: i64,
) -> ClaimCheckSerializer {
    ClaimCheckSerializer::new(inner, Arc::clone(pool) as _, max_size).unwrap()
}

/// `new DummyMessage(str_repeat('a', 1000))`.
fn large() -> php2rs_compatibility_tools::value::Object {
    dummy_message("a".repeat(1000))
}

fn command_bus() -> Vec<php2rs_rustfony_messenger::stamp::Stamp> {
    vec![Arc::new(BusNameStamp::new("command.bus"))]
}

/// `json_decode($encoded['body'], true)['id']`.
fn claim_id(encoded: &PhpArray) -> String {
    let Some(Value::String(body)) = encoded.get(&"body".into()) else {
        panic!("no body");
    };
    let Ok(Value::Array(claim)) = json::decode_assoc(body.as_bytes(), 512, false) else {
        panic!("not a claim");
    };
    match claim.get(&"id".into()) {
        Some(Value::String(id)) => id.to_string_lossy().into_owned(),
        other => panic!("no id: {other:?}"),
    }
}

fn headers_of(encoded: &PhpArray) -> PhpArray {
    match encoded.get(&"headers".into()) {
        Some(Value::Array(headers)) => headers.clone(),
        _ => PhpArray::new(),
    }
}

/// `$encoded['headers'][$name] = $value`.
fn set_header(encoded: &mut PhpArray, name: &str, value: impl Into<Value>) {
    let mut headers = headers_of(encoded);
    headers.insert(name, value.into());
    encoded.insert("headers", Value::Array(headers));
}

/// `$decoded->getMessage()->encodedEnvelope`.
fn encoded_envelope(decoded: &Envelope) -> PhpArray {
    decoding_failure(decoded)
        .expect("a MessageDecodingFailedException")
        .encoded_envelope()
        .cloned()
        .unwrap()
}

fn failure_message(decoded: &Envelope) -> String {
    decoding_failure(decoded)
        .expect("a MessageDecodingFailedException")
        .message()
        .to_string_lossy()
        .into_owned()
}

fn storage_failure(result: Result<PhpArray>) -> String {
    let e = result.unwrap_err();
    assert!(e.is_a(STORAGE), "{}", e.class());
    e.message().to_string_lossy().into_owned()
}

#[test]
fn testSmallEncodedEnvelopeIsReturnedUnchanged() {
    let inner = php_serializer();
    let serializer =
        ClaimCheckSerializer::new(Arc::clone(&inner), Arc::new(NeverPool), 10000).unwrap();
    let envelope = Envelope::new(dummy_message("hello"), Vec::new());

    assert_eq!(
        inner.encode(&envelope).unwrap(),
        serializer.encode(&envelope).unwrap()
    );
}

#[test]
fn testLargeEncodedEnvelopeIsStoredAndRestored() {
    let pool = Pool::new();
    let serializer = claim_check(php_serializer(), &pool, 512);
    let envelope = Envelope::new(large(), Vec::new());

    let encoded = serializer.encode(&envelope).unwrap();

    assert_eq!(
        Some(&Value::from("1")),
        headers_of(&encoded).get(&HEADER.into())
    );
    assert!(pool.value(&claim_id(&encoded)).is_some());
    assert!(envelopes_equal(
        &envelope,
        &serializer.decode(&encoded).unwrap()
    ));
}

#[test]
fn testTransportMetadataIsForwardedToTheInnerSerializer() {
    let envelope = Envelope::new(large(), Vec::new());
    let encoded = php_serializer().encode(&envelope).unwrap();
    let answer = envelope.clone();
    let extra = php_array! { "routing_key" => "urgent" };
    let expected = extra.clone();
    let inner = StubSerializer::new(
        move |_| Ok(encoded.clone()),
        move |encoded_envelope| {
            assert_eq!(
                Some(&Value::Array(expected.clone())),
                encoded_envelope.get(&"extra".into())
            );
            Ok(answer.clone())
        },
    );
    let pool = Pool::new();
    let serializer = claim_check(Arc::clone(&inner) as _, &pool, 512);

    let mut encoded = serializer.encode(&envelope).unwrap();
    encoded.insert("extra", Value::Array(extra));
    serializer.decode(&encoded).unwrap();

    assert_eq!(1, inner.decoded.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn testMissingClaimProducesDecodingFailure() {
    let pool = Pool::new();
    let serializer = claim_check(php_serializer(), &pool, 512);
    let encoded = serializer
        .encode(&Envelope::new(large(), Vec::new()))
        .unwrap();
    pool.remove(&claim_id(&encoded)).unwrap();

    let decoded = serializer.decode(&encoded).unwrap();

    assert_eq!(encoded, encoded_envelope(&decoded));
    assert!(
        decoding_failure(&decoded)
            .unwrap()
            .previous()
            .is_some_and(|previous| previous.is_a(NOT_FOUND))
    );
}

#[test]
fn testFailureToRetrieveAClaimKeepsTheBusOfItsEnvelope() {
    let pool = Pool::new();
    let serializer = claim_check(php_serializer(), &pool, 512);
    let encoded = serializer
        .encode(&Envelope::new(large(), command_bus()))
        .unwrap();
    pool.take();

    let decoded = serializer.decode(&encoded).unwrap();

    assert!(decoding_failure(&decoded).is_some());
    assert_eq!(1, decoded.all().len());
    assert_eq!(1, decoded.all_of(BusNameStamp::CLASS).len());
    assert_eq!(
        "command.bus",
        decoded
            .last_of::<BusNameStamp>(BusNameStamp::CLASS)
            .unwrap()
            .get_bus_name()
            .as_str()
    );
}

#[test]
fn testReferenceNamingAnotherBusThanItsClaimProducesDecodingFailure() {
    let pool = Pool::new();
    let serializer = claim_check(php_serializer(), &pool, 512);
    let mut encoded = serializer
        .encode(&Envelope::new(large(), command_bus()))
        .unwrap();
    set_header(&mut encoded, BUS_HEADER, "event.bus");

    let decoded = serializer.decode(&encoded).unwrap();

    assert!(failure_message(&decoded).contains("integrity"));
    assert_eq!(0, decoded.all().len());
}

#[test]
fn testFailureOfAReferenceCarriesOnlyWhatAReferenceHolds() {
    let pool = Pool::new();
    let serializer = claim_check(php_serializer(), &pool, 512);
    let mut encoded = serializer
        .encode(&Envelope::new(large(), command_bus()))
        .unwrap();

    let Some(Value::String(body)) = encoded.get(&"body".into()) else {
        panic!("no body");
    };
    let body = body.to_string_lossy().into_owned();
    let mut forged = encoded.clone();
    forged.insert(
        "body",
        Value::from(format!(
            "{},\"type\":\"forged\"}}",
            body.strip_suffix('}').unwrap()
        )),
    );
    set_header(
        &mut forged,
        &format!("X-Message-Stamp-{}", DelayStamp::CLASS),
        "[{\"delay\":1000}]",
    );

    let claims = pool.take();
    assert_eq!(
        encoded,
        encoded_envelope(&serializer.decode(&forged).unwrap())
    );

    pool.restore(claims);
    set_header(&mut forged, BUS_HEADER, "event.bus");
    set_header(&mut encoded, BUS_HEADER, "event.bus");
    assert_eq!(
        encoded,
        encoded_envelope(&serializer.decode(&forged).unwrap())
    );

    forged.insert("body", Value::from("not a reference"));
    encoded.insert("body", Value::from("null"));
    assert_eq!(
        encoded,
        encoded_envelope(&serializer.decode(&forged).unwrap())
    );
}

#[test]
fn testFailureOfAnUnsignedReferenceIsNotReadAsAMessageOnceSigned() {
    let pool = Pool::new();
    let serializer = claim_check(
        Arc::new(SigningSerializer::new(json_serializer(), "secret", None, false).unwrap()),
        &pool,
        200_000,
    );
    let failure_serializer =
        SigningSerializer::new(php_serializer(), "secret", None, true).unwrap();

    let mut forged = PhpArray::new();
    let body = php_serializer()
        .encode(&Envelope::new(dummy_message("forged"), Vec::new()))
        .unwrap()
        .get(&"body".into())
        .cloned()
        .unwrap();
    forged.insert("body", body);
    set_header(&mut forged, HEADER, "1");
    let retry = serializer
        .encode(
            &serializer
                .decode(&forged)
                .unwrap()
                .with_stamp(RedeliveryStamp::new(1, None)),
        )
        .unwrap();

    assert!(decoding_failure(&serializer.decode(&retry).unwrap()).is_some());
    assert!(decoding_failure(&failure_serializer.decode(&retry).unwrap()).is_some());
}

#[test]
fn testFailureOfAnUnsignedReferenceCarriesNoStampOnceSigned() {
    let pool = Pool::new();
    let serializer = claim_check(
        Arc::new(SigningSerializer::new(json_serializer(), "secret", None, true).unwrap()),
        &pool,
        200_000,
    );

    let mut forged = PhpArray::new();
    forged.insert("body", Value::from("{\"id\":\"none\",\"digest\":\"none\"}"));
    set_header(&mut forged, HEADER, "1");
    set_header(
        &mut forged,
        TYPE_HEADER,
        Value::Array(php_array!["not a string"]),
    );
    set_header(
        &mut forged,
        &format!("X-Message-Stamp-{}", DelayStamp::CLASS),
        "[{\"delay\":1000}]",
    );
    let retry = serializer
        .encode(
            &serializer
                .decode(&forged)
                .unwrap()
                .with_stamp(RedeliveryStamp::new(1, None)),
        )
        .unwrap();
    let failure = serializer.decode(&retry).unwrap();

    assert!(decoding_failure(&failure).is_some());
    assert_eq!(1, RedeliveryStamp::get_retry_count_from_envelope(&failure));
    assert!(failure.last(DelayStamp::CLASS).is_none());
}

#[test]
fn testChangedClaimProducesDecodingFailure() {
    let pool = Pool::new();
    let serializer = claim_check(php_serializer(), &pool, 512);
    let encoded = serializer
        .encode(&Envelope::new(large(), Vec::new()))
        .unwrap();
    pool.store(&claim_id(&encoded), Value::from("changed"))
        .unwrap();

    let decoded = serializer.decode(&encoded).unwrap();

    assert!(failure_message(&decoded).contains("integrity"));
}

#[test]
fn testFailureToRetrieveAClaimIsSentAgainWithItsReference() {
    let pool = Pool::new();
    let serializer = claim_check(json_serializer(), &pool, 300);
    let text = "a".repeat(1000);
    let encoded = serializer
        .encode(&Envelope::new(
            crate::serializer_test::dummy(&text),
            Vec::new(),
        ))
        .unwrap();
    let claims = pool.take();
    let failure = serializer.decode(&encoded).unwrap();
    pool.restore(claims);

    let encoded_failure = serializer
        .encode(&failure.with_stamp(RedeliveryStamp::new(1, None)))
        .unwrap();

    assert_eq!(1, pool.len());
    assert_eq!(
        encoded.get(&"body".into()),
        encoded_failure.get(&"body".into())
    );

    let failure = serializer.decode(&encoded_failure).unwrap();

    let reference = encoded_envelope(&failure);
    assert_eq!(1, RedeliveryStamp::get_retry_count_from_envelope(&failure));
    crate::failure_integration_test::assert_dummy_message(
        &text,
        serializer.decode(&reference).unwrap().get_message(),
    );
}

#[test]
fn testMessageTypeDoesNotRetrieveClaim() {
    let pool = Pool::new();
    let serializer = claim_check(php_serializer(), &pool, 512);
    let encoded = serializer
        .encode(&Envelope::new(large(), Vec::new()))
        .unwrap();
    pool.remove(&claim_id(&encoded)).unwrap();

    let aware = serializer.as_message_type_aware().unwrap();
    let (message_type, _) =
        symfony_deprecation_contracts::collect(|| aware.get_message_type(&encoded, true));
    assert_eq!(Some(DUMMY_MESSAGE.to_owned()), message_type);
}

#[test]
fn testMessageTypeIsDelegatedForRegularEnvelope() {
    let serializer =
        ClaimCheckSerializer::new(php_serializer(), Arc::new(NeverPool), 10000).unwrap();
    let encoded = serializer
        .encode(&Envelope::new(dummy_message("hello"), Vec::new()))
        .unwrap();

    let (message_type, deprecations) =
        symfony_deprecation_contracts::collect(|| serializer.get_message_type(&encoded, true));

    assert_eq!(Some(DUMMY_MESSAGE.to_owned()), message_type);
    assert_message_type_deprecation(ClaimCheckSerializer::CLASS, &deprecations);
}

/// `expectUserDeprecationMessage(...)` for `$class::getMessageType()`.
pub(crate) fn assert_message_type_deprecation(
    class: &str,
    deprecations: &[symfony_deprecation_contracts::Deprecation],
) {
    let expected = format!(
        "Since symfony/messenger 8.2: The \"{class}::getMessageType()\" method is deprecated, \"{}\" does not need it when it signs every message.",
        SigningSerializer::CLASS
    );
    assert!(
        deprecations
            .iter()
            .any(|deprecation| deprecation.message == expected.as_bytes()),
        "{deprecations:?}"
    );
}

#[test]
fn testComposesWithSigningSerializer() {
    let pool = Pool::new();
    let serializer = claim_check(
        Arc::new(SigningSerializer::new(php_serializer(), "secret", None, false).unwrap()),
        &pool,
        512,
    );
    let envelope = Envelope::new(large(), Vec::new());

    let encoded = serializer.encode(&envelope).unwrap();

    assert!(!headers_of(&encoded).contains_key(&"Body-Sign".into()));
    let Some(Value::String(data)) = pool.value(&claim_id(&encoded)) else {
        panic!("no claim");
    };
    assert!(data.to_string_lossy().contains("Body-Sign"));
    let decoded = serializer.decode(&encoded).unwrap();
    assert_eq!(
        envelope.get_message().properties(),
        decoded.get_message().properties()
    );
    assert!(
        decoded
            .last_of::<TrustStamp>(TrustStamp::CLASS)
            .is_some_and(|stamp| stamp.is_trusted())
    );
}

#[test]
fn testReferenceThatExceedsMaximumSizeIsRemoved() {
    let pool = Pool::new();
    let serializer = claim_check(php_serializer(), &pool, 1);

    let message = storage_failure(serializer.encode(&Envelope::new(large(), Vec::new())));

    assert_eq!(0, pool.len());
    assert!(message.contains("reference is larger"), "{message}");
}

fn failing(saves: bool, cleanup: fn() -> Result<bool>, max_size: i64) -> String {
    let serializer = ClaimCheckSerializer::new(
        php_serializer(),
        Arc::new(FailingPool { saves, cleanup }),
        max_size,
    )
    .unwrap();

    storage_failure(serializer.encode(&Envelope::new(large(), Vec::new())))
}

#[test]
fn testCacheSaveFailureThrowsStorageException() {
    let message = failing(false, || Ok(true), 512);

    assert!(
        message.contains("Unable to store the claim check"),
        "{message}"
    );
}

#[test]
fn testReferenceSizeErrorIsReportedWhenCleanupFails() {
    let message = failing(
        true,
        || Err(Arc::new(Thrown::new("RuntimeException", "Cleanup failed.", 0)) as Throwable),
        1,
    );

    assert!(message.contains("reference is larger"), "{message}");
}

#[test]
fn testReferenceSizeErrorIsReportedWhenCleanupReturnsFalse() {
    let message = failing(true, || Ok(false), 1);

    assert!(message.contains("reference is larger"), "{message}");
}

#[test]
fn testRejectsInvalidMaximumSize() {
    let e = ClaimCheckSerializer::new(php_serializer(), Arc::new(NeverPool), 0).unwrap_err();

    assert!(e.is_a("InvalidArgumentException"));
    assert!(
        e.message()
            .to_string_lossy()
            .contains("maximum size must be greater than zero")
    );
}
