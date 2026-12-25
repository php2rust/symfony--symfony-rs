//! Port of Symfony\Component\Messenger\Tests\Transport\Serialization\SigningSerializerTest.php.
//!
//! The signatures and verdicts are also checked against PHP's,
//! recorded in tests/data/signing.json.
//!
//! Upstream: symfony/messenger Tests/Transport/Serialization/SigningSerializerTest.php

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};

use php_value::constants::Registry;
use php_value::reflection::ClassInfo;
use php_value::serialize::{Classes, serialize, unserialize};
use php_value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value, base64};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use symfony_messenger::stamp::{BusNameStamp, DelayStamp, RedeliveryStamp, Stamp};
use symfony_messenger::transport::serialization::classes::{
    self, declared, spl_autoload_register, spl_autoload_unregister,
};
use symfony_messenger::transport::serialization::php_serializer::addslashes;
use symfony_messenger::transport::serialization::{
    MessageTypeAwareSerializerInterface, PhpSerializer, SerializerInterface, SigningSerializer,
};

use crate::php_serializer_test::{
    DUMMY_MESSAGE_ENUM, DummyMessage, DummyStampHoldingAnObject, decoding_failure, dummy_message,
    load_fixtures, replace, serialized,
};
use crate::support::{CHILD_DUMMY_MESSAGE, DUMMY_MESSAGE, DUMMY_MESSAGE_INTERFACE};

const INVALID_MESSAGE_SIGNATURE: &str =
    "Symfony\\Component\\Messenger\\Exception\\InvalidMessageSignatureException";

/// `ChildDummyMessage extends DummyMessage`.
#[derive(Debug, Clone)]
struct ChildDummyMessage(PhpString);

impl PhpObject for ChildDummyMessage {
    fn class(&self) -> &str {
        CHILD_DUMMY_MESSAGE
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{DUMMY_MESSAGE}\0message"),
            Value::String(self.0.clone()),
        );
        properties
    }
}

/// The fixtures, and the parents and interfaces `is_a()` reads.
pub(crate) fn load() {
    static ONCE: Once = Once::new();
    load_fixtures();
    ONCE.call_once(|| {
        let dummy = ClassInfo::new(DUMMY_MESSAGE).implements(DUMMY_MESSAGE_INTERFACE);
        classes::register_class_info(&ClassInfo::new(CHILD_DUMMY_MESSAGE).extends(&dummy));
        classes::register_class_info(&dummy);
        classes::register_class(CHILD_DUMMY_MESSAGE, |properties| {
            let message = declared(properties, DUMMY_MESSAGE)
                .into_iter()
                .find_map(|(name, value)| match (name.as_str(), value) {
                    ("message", Value::String(s)) => Some(s),
                    _ => None,
                })
                .unwrap_or_default();
            Ok(Arc::new(ChildDummyMessage(message)) as Object)
        });
    });
}

type MessageTypeFn = Box<dyn Fn(&PhpArray) -> Option<String> + Send + Sync>;
type DecodeFn = Box<dyn Fn(&PhpArray) -> Result<Envelope> + Send + Sync>;
type EncodeFn = Box<dyn Fn(&Envelope) -> Result<PhpArray> + Send + Sync>;

/// The anonymous inner serializers of the tests.
struct Inner {
    /// `Some`: it implements `MessageTypeAwareSerializerInterface`.
    message_type: Option<MessageTypeFn>,
    decode: DecodeFn,
    encode: EncodeFn,
    decoded: AtomicBool,
    received_headers: Mutex<Value>,
}

impl Inner {
    fn new(decode: DecodeFn, encode: EncodeFn) -> Self {
        Self {
            message_type: None,
            decode,
            encode,
            decoded: AtomicBool::new(false),
            received_headers: Mutex::new(Value::Array(PhpArray::new())),
        }
    }

    fn aware(message_type: MessageTypeFn, decode: DecodeFn, encode: EncodeFn) -> Self {
        Self {
            message_type: Some(message_type),
            ..Self::new(decode, encode)
        }
    }
}

impl SerializerInterface for Inner {
    fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
        self.decoded.store(true, Ordering::SeqCst);
        *self.received_headers.lock().unwrap() = encoded_envelope
            .get(&"headers".into())
            .cloned()
            .unwrap_or_else(|| Value::Array(PhpArray::new()));
        (self.decode)(encoded_envelope)
    }

    fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
        (self.encode)(envelope)
    }

    fn as_message_type_aware(&self) -> Option<&dyn MessageTypeAwareSerializerInterface> {
        self.message_type.is_some().then_some(self as _)
    }
}

impl MessageTypeAwareSerializerInterface for Inner {
    fn get_message_type(&self, encoded_envelope: &PhpArray) -> Option<String> {
        self.message_type.as_ref()?(encoded_envelope)
    }
}

fn hello() -> DecodeFn {
    Box::new(|_| Ok(Envelope::new(dummy_message("hello"), vec![])))
}

fn returns(encoded: PhpArray) -> EncodeFn {
    Box::new(move |_| Ok(encoded.clone()))
}

fn array(pairs: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, value.clone());
    }
    array
}

fn irrelevant() -> PhpArray {
    array(&[("body", Value::from("irrelevant"))])
}

fn type_header() -> MessageTypeFn {
    Box::new(|encoded| match headers(encoded).get(&"type".into()) {
        Some(Value::String(s)) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    })
}

fn headers(encoded: &PhpArray) -> PhpArray {
    match encoded.get(&"headers".into()) {
        Some(Value::Array(headers)) => headers.clone(),
        _ => PhpArray::new(),
    }
}

fn signing(inner: Arc<dyn SerializerInterface>, signed_types: &[&str]) -> SigningSerializer {
    load();
    SigningSerializer::new(
        inner,
        "secret-key",
        signed_types.iter().map(|&t| t.to_owned()).collect(),
        None,
    )
}

/// `createSerializer()`.
fn create_serializer(signed_types: &[&str]) -> SigningSerializer {
    signing(Arc::new(PhpSerializer::new()), signed_types)
}

/// `sign()`: what the signing serializer writes over `encoded`.
fn sign(encoded: PhpArray) -> PhpArray {
    let inner = Inner::new(
        Box::new(|_| Err(Arc::new(Thrown::new("BadMethodCallException", "", 0)) as Throwable)),
        returns(encoded),
    );
    signing(Arc::new(inner), &[DUMMY_MESSAGE])
        .encode(&Envelope::new(dummy_message("hello"), vec![]))
        .unwrap()
}

/// The message is a `MessageDecodingFailedException` whose previous one
/// is an `InvalidMessageSignatureException`; its message.
fn assert_invalid_signature(envelope: &Envelope) -> String {
    let failure = decoding_failure(envelope).expect("a MessageDecodingFailedException");
    let previous = failure.previous.expect("a previous exception");
    assert!(previous.is_a(INVALID_MESSAGE_SIGNATURE));
    previous.message().to_string_lossy().into_owned()
}

fn message_text(envelope: &Envelope) -> Option<String> {
    let message = envelope.get_message();
    if let Some(m) = message.downcast_ref::<DummyMessage>() {
        return Some(m.0.to_string_lossy().into_owned());
    }
    message
        .downcast_ref::<ChildDummyMessage>()
        .map(|m| m.0.to_string_lossy().into_owned())
}

fn body_with(search: &[u8], with: &[u8], envelope: Envelope) -> PhpArray {
    let body = addslashes(&replace(&serialized(envelope), search, with));
    array(&[
        ("body", Value::String(body.into())),
        ("headers", Value::Array(PhpArray::new())),
    ])
}

fn std_class_envelope() -> Envelope {
    Envelope::new(crate::support::std_class(), vec![])
}

#[test]
fn testEncodeAddsSignatureHeadersWhenTypeIsSigned() {
    let encoded = create_serializer(&[DUMMY_MESSAGE])
        .encode(&Envelope::new(dummy_message("hello"), vec![]))
        .unwrap();
    let headers = headers(&encoded);
    assert!(encoded.contains_key(&"headers".into()));
    assert!(headers.contains_key(&"Body-Sign".into()));
    assert_eq!(
        Some(&Value::from("sha256")),
        headers.get(&"Sign-Algo".into())
    );
    assert!(
        matches!(headers.get(&"Body-Sign".into()), Some(Value::String(s)) if !s.as_bytes().is_empty())
    );
}

#[test]
fn testEncodeDoesNotAddSignatureForUnsignedType() {
    let encoded = create_serializer(&[])
        .encode(&Envelope::new(dummy_message("hello"), vec![]))
        .unwrap();
    assert!(!encoded.contains_key(&"headers".into()));
}

#[test]
fn testDecodeAcceptsValidSignature() {
    let serializer = create_serializer(&[DUMMY_MESSAGE]);
    let encoded = serializer
        .encode(&Envelope::new(dummy_message("hello"), vec![]))
        .unwrap();
    let decoded = serializer.decode(&encoded).unwrap();
    assert_eq!(DUMMY_MESSAGE, decoded.message_class());
}

#[test]
fn testDecodeRejectsMissingSignature() {
    let serializer = create_serializer(&[DUMMY_MESSAGE]);
    let encoded = PhpSerializer::new()
        .encode(&Envelope::new(dummy_message("hello"), vec![]))
        .unwrap();
    assert_invalid_signature(&serializer.decode(&encoded).unwrap());
}

#[test]
fn testDecodeRejectsInvalidSignature() {
    let serializer = create_serializer(&[DUMMY_MESSAGE]);
    let mut encoded = serializer
        .encode(&Envelope::new(dummy_message("hello"), vec![]))
        .unwrap();
    let mut headers = headers(&encoded);
    headers.insert("Body-Sign", Value::from("tampered"));
    encoded.insert("headers", Value::Array(headers));
    assert_invalid_signature(&serializer.decode(&encoded).unwrap());
}

#[test]
fn testDecodeDoesNotInvokeInnerSerializerWhenSignatureIsInvalid() {
    let inner = Arc::new(Inner::aware(
        Box::new(|_| Some(DUMMY_MESSAGE.to_owned())),
        hello(),
        returns(irrelevant()),
    ));
    let serializer = signing(inner.clone(), &[DUMMY_MESSAGE]);
    let encoded = array(&[
        ("body", Value::from("irrelevant")),
        (
            "headers",
            Value::Array(array(&[
                ("Body-Sign", Value::from("tampered")),
                ("Sign-Algo", Value::from("sha256")),
            ])),
        ),
    ]);
    assert_invalid_signature(&serializer.decode(&encoded).unwrap());
    assert!(
        !inner.decoded.load(Ordering::SeqCst),
        "The inner serializer must not be invoked when a signed message has an invalid signature."
    );
}

#[test]
fn testDecodeRejectsNonStringSignature() {
    let serializer = create_serializer(&[DUMMY_MESSAGE]);
    let mut encoded = serializer
        .encode(&Envelope::new(dummy_message("hello"), vec![]))
        .unwrap();
    let mut headers = headers(&encoded);
    let sign = headers.get(&"Body-Sign".into()).cloned().unwrap();
    headers.insert("Body-Sign", Value::Array(PhpArray::list([sign])));
    encoded.insert("headers", Value::Array(headers));
    assert_invalid_signature(&serializer.decode(&encoded).unwrap());
}

#[test]
fn testDecodeRejectsMissingSignatureBeforeInvokingTypeAwareInnerSerializer() {
    let inner = Arc::new(Inner::aware(
        type_header(),
        hello(),
        Box::new(|envelope| {
            Ok(array(&[
                ("body", Value::from("irrelevant")),
                (
                    "headers",
                    Value::Array(array(&[("type", Value::from(envelope.message_class()))])),
                ),
            ]))
        }),
    ));
    let serializer = signing(inner.clone(), &[DUMMY_MESSAGE]);
    let encoded = array(&[
        ("body", Value::from("irrelevant")),
        (
            "headers",
            Value::Array(array(&[("type", Value::from(DUMMY_MESSAGE))])),
        ),
    ]);
    assert_invalid_signature(&serializer.decode(&encoded).unwrap());
    assert!(
        !inner.decoded.load(Ordering::SeqCst),
        "A signed message arriving without a signature must be rejected before the inner serializer is invoked."
    );
}

#[test]
fn testDecodeDoesNotRejectUnsignedTypeReportedByTypeAwareInnerSerializer() {
    let inner = Inner::aware(type_header(), hello(), returns(irrelevant()));
    let serializer = signing(Arc::new(inner), &[]);
    // a stray (and here invalid) signature on a type that is not
    // configured for signing is ignored
    let decoded = serializer
        .decode(&array(&[
            ("body", Value::from("irrelevant")),
            (
                "headers",
                Value::Array(array(&[
                    ("type", Value::from(DUMMY_MESSAGE)),
                    ("Body-Sign", Value::from("not-a-valid-signature")),
                    ("Sign-Algo", Value::from("sha256")),
                ])),
            ),
        ]))
        .unwrap();
    assert_eq!(DUMMY_MESSAGE, decoded.message_class());
}

#[test]
fn testDecodeRejectsMissingSignatureOfTheDecodedMessageWhateverTheReportedType() {
    let inner = Inner::aware(
        Box::new(|_| Some("stdClass".to_owned())),
        hello(),
        returns(irrelevant()),
    );
    let envelope = signing(Arc::new(inner), &[DUMMY_MESSAGE])
        .decode(&array(&[
            ("body", Value::from("irrelevant")),
            ("headers", Value::Array(PhpArray::new())),
        ]))
        .unwrap();
    assert_eq!(
        format!("Message \"{DUMMY_MESSAGE}\" requires a signature but none was found."),
        assert_invalid_signature(&envelope)
    );
}

#[test]
fn testDecodeDoesNotRejectUnknownTypeWhenNoMessageTypeRequiresSignature() {
    let inner = Inner::aware(Box::new(|_| None), hello(), returns(irrelevant()));
    let decoded = signing(Arc::new(inner), &[]).decode(&irrelevant()).unwrap();
    assert_eq!(DUMMY_MESSAGE, decoded.message_class());
}

#[test]
fn testDecodePassesHeadersThroughWhenNoMessageTypeRequiresSignature() {
    let inner = Arc::new(Inner::aware(
        Box::new(|_| None),
        hello(),
        returns(irrelevant()),
    ));
    let serializer = signing(inner.clone(), &[]);
    let headers = array(&[
        ("Body-Sign", Value::from("not-a-valid-signature")),
        ("Sign-Algo", Value::from("sha256")),
    ]);
    let decoded = serializer
        .decode(&array(&[
            ("body", Value::from("irrelevant")),
            ("headers", Value::Array(headers.clone())),
        ]))
        .unwrap();
    assert_eq!(DUMMY_MESSAGE, decoded.message_class());
    assert_eq!(
        Value::Array(headers),
        *inner.received_headers.lock().unwrap()
    );
}

#[test]
fn testDecodeRejectsMessageWithoutSignatureWhenTypeAwareInnerSerializerCannotDetermineType() {
    let inner = Arc::new(Inner::aware(
        Box::new(|_| None),
        hello(),
        returns(irrelevant()),
    ));
    let serializer = signing(inner.clone(), &[DUMMY_MESSAGE]);
    assert_invalid_signature(&serializer.decode(&irrelevant()).unwrap());
    assert!(
        !inner.decoded.load(Ordering::SeqCst),
        "A message whose type cannot be determined and that carries no signature must not be decoded."
    );
}

#[test]
fn testDecodeAcceptsValidSignatureRegardlessOfReportedType() {
    // not consulted: a valid signature is enough
    let inner = Inner::aware(
        Box::new(|_| None),
        hello(),
        returns(array(&[("body", Value::from("the-body"))])),
    );
    let serializer = signing(Arc::new(inner), &[DUMMY_MESSAGE]);
    let decoded = serializer
        .decode(
            &serializer
                .encode(&Envelope::new(dummy_message("hello"), vec![]))
                .unwrap(),
        )
        .unwrap();
    assert_eq!(DUMMY_MESSAGE, decoded.message_class());
}

#[test]
fn testEncodeSignsWhenSignedTypeIsInterfaceImplementedByMessage() {
    let encoded = create_serializer(&[DUMMY_MESSAGE_INTERFACE])
        .encode(&Envelope::new(dummy_message("hello"), vec![]))
        .unwrap();
    let headers = headers(&encoded);
    assert!(encoded.contains_key(&"headers".into()));
    assert!(headers.contains_key(&"Body-Sign".into()));
    assert!(headers.contains_key(&"Sign-Algo".into()));
}

#[test]
fn testDecodeVerifiesWhenSignedTypeIsParentClassOfMessage() {
    let serializer = create_serializer(&[DUMMY_MESSAGE]);
    // Encode with signature by using the SigningSerializer against a child instance
    let mut encoded = serializer
        .encode(&Envelope::new(
            Arc::new(ChildDummyMessage("child".into())),
            vec![],
        ))
        .unwrap();
    // Tamper by removing signature to ensure verification occurs for child type
    let mut headers = headers(&encoded);
    headers.remove(&"Body-Sign".into());
    encoded.insert("headers", Value::Array(headers));
    assert_invalid_signature(&serializer.decode(&encoded).unwrap());
}

/// `provideEnumCasesCarriedBySignedMessages()`.
fn enum_cases_carried_by_signed_messages() -> Vec<(&'static str, Vec<u8>, Vec<u8>)> {
    load();
    let a = classes::enum_case(DUMMY_MESSAGE_ENUM, "A").unwrap();
    let mut stamps = PhpArray::new();
    stamps.insert(
        crate::php_serializer_test::DUMMY_STAMP_HOLDING_AN_OBJECT,
        Value::Array(PhpArray::list([Value::Object(Arc::new(
            DummyStampHoldingAnObject(Arc::clone(&a)),
        ))])),
    );
    let stamps = serialize(&Value::Array(stamps)).as_bytes().to_vec();
    let enum_a = serialize(&Value::Object(a)).as_bytes().to_vec();
    vec![
        (
            "in the stamps",
            b"a:0:{}".to_vec(),
            replace(
                &stamps,
                &enum_a,
                br#"E:33:"Unknown\Missing\EnumName:CaseName";"#,
            ),
        ),
        (
            "in a property of the message",
            br#"s:5:"hello""#.to_vec(),
            br#"E:33:"Unknown\Missing\EnumName:CaseName""#.to_vec(),
        ),
    ]
}

#[test]
fn testDecodeRejectsMissingSignatureWithoutAutoloadingTheEnumsTheBodyCarries() {
    for (name, search, with) in enum_cases_carried_by_signed_messages() {
        let serializer = create_serializer(&[DUMMY_MESSAGE]);
        let encoded = body_with(
            &search,
            &with,
            Envelope::new(dummy_message("hello"), vec![]),
        );
        let requested = Arc::new(Mutex::new(Vec::<String>::new()));
        let recorder = Arc::clone(&requested);
        let id = spl_autoload_register(
            move |class| {
                recorder.lock().unwrap().push(class.to_owned());
                Ok(())
            },
            true,
        );
        let envelope = serializer.decode(&encoded);
        spl_autoload_unregister(id);
        let envelope = envelope.unwrap();

        assert!(
            !requested
                .lock()
                .unwrap()
                .iter()
                .any(|c| c == "Unknown\\Missing\\EnumName"),
            "{name}"
        );
        assert_eq!(
            format!("Message \"{DUMMY_MESSAGE}\" requires a signature but none was found."),
            assert_invalid_signature(&envelope),
            "{name}"
        );
    }
}

#[test]
fn testDecodeRejectsMissingSignatureOfAMessageThatAStampHoldsToo() {
    // provideMessagesThatAStampHoldsToo()
    for (name, search, with) in [
        (
            "carrying an enum case whose class is not loaded",
            br#"s:5:"hello""#.as_slice(),
            br#"E:33:"Unknown\Missing\EnumName:CaseName""#.as_slice(),
        ),
        (
            "carrying a string that contains \"C:\"",
            br#"s:5:"hello""#.as_slice(),
            br#"s:6:"C:\foo""#.as_slice(),
        ),
    ] {
        load();
        let message = dummy_message("hello");
        let stamp: Stamp = Arc::new(DummyStampHoldingAnObject(Arc::clone(&message)));
        let encoded = body_with(search, with, Envelope::new(message, vec![stamp]));
        let envelope = create_serializer(&[DUMMY_MESSAGE])
            .decode(&encoded)
            .unwrap();
        assert_eq!(
            format!("Message \"{DUMMY_MESSAGE}\" requires a signature but none was found."),
            assert_invalid_signature(&envelope),
            "{name}"
        );
    }
}

#[test]
fn testDecodeAcceptsUnsignedMessageThatAStampHoldsToo() {
    let serializer = create_serializer(&[DUMMY_MESSAGE_ENUM]);
    let message = dummy_message("C:\\foo");
    let stamp: Stamp = Arc::new(DummyStampHoldingAnObject(Arc::clone(&message)));
    let envelope = serializer
        .decode(
            &serializer
                .encode(&Envelope::new(message, vec![stamp]))
                .unwrap(),
        )
        .unwrap();
    assert_eq!(DUMMY_MESSAGE, envelope.message_class());
    assert_eq!(Some("C:\\foo".to_owned()), message_text(&envelope));
}

#[test]
fn testDecodeRejectsUnsignedMessageOfAClassThatDoesNotExist() {
    // provideUnsignedMessagesOfClassesThatDoNotExist()
    for (name, message) in [
        (
            "object",
            br#"O:25:"Unknown\Missing\ClassName":0:{}"#.as_slice(),
        ),
        (
            "enum case",
            br#"E:33:"Unknown\Missing\EnumName:CaseName";"#.as_slice(),
        ),
    ] {
        let serializer = create_serializer(&[DUMMY_MESSAGE]);
        let encoded = body_with(b"O:8:\"stdClass\":0:{}", message, std_class_envelope());
        let envelope = serializer.decode(&encoded).unwrap();
        assert!(decoding_failure(&envelope).is_some(), "{name}");
    }
}

#[test]
fn testDecodeRejectsUnsignedEnumCaseOfASignedType() {
    let serializer = create_serializer(&[DUMMY_MESSAGE_ENUM]);
    let case = format!("{DUMMY_MESSAGE_ENUM}:A");
    let encoded = body_with(
        b"O:8:\"stdClass\":0:{}",
        format!("E:{}:\"{case}\";", case.len()).as_bytes(),
        std_class_envelope(),
    );
    let envelope = serializer.decode(&encoded).unwrap();
    assert_eq!(
        format!("Message \"{DUMMY_MESSAGE_ENUM}\" requires a signature but none was found."),
        assert_invalid_signature(&envelope)
    );
}

#[test]
fn testDecodeFailureThrownByTheInnerSerializerIsThrown() {
    let inner = Inner::new(
        Box::new(|_| {
            Err(Arc::new(MessengerException::new(
                ExceptionClass::MessageDecodingFailed(PhpArray::new()),
                "Cannot decode.",
            )) as Throwable)
        }),
        returns(array(&[("body", Value::from("the-body"))])),
    );
    let serializer = signing(Arc::new(inner), &[DUMMY_MESSAGE]);
    let error = serializer
        .decode(
            &serializer
                .encode(&Envelope::new(dummy_message("hello"), vec![]))
                .unwrap(),
        )
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException"));
    assert_eq!("Cannot decode.", error.message().to_string_lossy());
}

#[test]
fn testExceptionThrownByTheInnerSerializerIsThrownAsADecodingFailure() {
    let exception: Throwable = Arc::new(Thrown::new(
        "RuntimeException",
        "Cannot fetch the key.",
        123,
    ));
    let thrown = Arc::clone(&exception);
    let inner = Inner::new(
        Box::new(move |_| Err(Arc::clone(&thrown))),
        returns(array(&[("body", Value::from("the-body"))])),
    );
    let serializer = signing(Arc::new(inner), &[DUMMY_MESSAGE]);
    let error = serializer
        .decode(
            &serializer
                .encode(&Envelope::new(dummy_message("hello"), vec![]))
                .unwrap(),
        )
        .expect_err("An exception should have been thrown.");
    assert!(error.is_a("Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException"));
    assert_eq!("Cannot fetch the key.", error.message().to_string_lossy());
    assert_eq!(Value::Int(123), error.code());
    assert!(Arc::ptr_eq(&exception, &error.previous().unwrap()));
}

#[test]
fn testDecodeRejectsAnUnsignedDecodeFailureThatCarriesASignedEnvelope() {
    let serializer = create_serializer(&[DUMMY_MESSAGE]);
    let signed = serializer
        .encode(&Envelope::new(dummy_message("hello"), vec![]))
        .unwrap();
    let failure = MessengerException::new(
        ExceptionClass::MessageDecodingFailed(signed),
        "Cannot decode.",
    );
    let wrapper = PhpSerializer::new()
        .encode(&Envelope::new(
            Arc::new(failure),
            vec![Arc::new(BusNameStamp::new("other_bus")) as Stamp],
        ))
        .unwrap();

    let envelope = serializer.decode(&wrapper).unwrap();

    assert_invalid_signature(&envelope);
    assert_eq!(
        Some(&wrapper),
        decoding_failure(&envelope).unwrap().encoded_envelope()
    );
    assert!(envelope.last(BusNameStamp::CLASS).is_none());
}

#[test]
fn testDecodeFailureOfASignedMessageCanBeReplayedWithPhpSerializer() {
    let serializer = create_serializer(&[DUMMY_MESSAGE]);
    let body = addslashes(&replace(
        &serialized(Envelope::new(dummy_message("hello"), vec![])),
        br#"s:5:"hello";"#,
        br#"O:25:"Unknown\Missing\ClassName":0:{}"#,
    ));
    let encoded = sign(array(&[("body", Value::String(body.into()))]));

    let failed = serializer.decode(&encoded).unwrap();

    assert_eq!(
        Some(&encoded),
        decoding_failure(&failed).unwrap().encoded_envelope()
    );

    let envelope = serializer
        .decode(
            &serializer
                .encode(&failed.with([
                    Arc::new(DelayStamp::new(1000)) as Stamp,
                    Arc::new(RedeliveryStamp::new(1, None)) as Stamp,
                ]))
                .unwrap(),
        )
        .unwrap();
    let failure = decoding_failure(&envelope).expect("a MessageDecodingFailedException");

    assert_eq!(Some(&encoded), failure.encoded_envelope());
    assert_eq!(
        Some(1),
        envelope
            .last_of::<RedeliveryStamp>(RedeliveryStamp::CLASS)
            .map(|stamp| stamp.get_retry_count())
    );

    let replayed = serializer
        .decode(failure.encoded_envelope().unwrap())
        .unwrap();
    let replayed = decoding_failure(&replayed).expect("a MessageDecodingFailedException");
    assert_eq!(
        "Could not decode Envelope: Message class \"Unknown\\Missing\\ClassName\" not found during decoding.",
        replayed.message.to_string_lossy()
    );
}

// The signatures and verdicts of PHP's SigningSerializer, recorded by
// oracle/recorders/messenger_signing.php.

fn recorded() -> Option<serde_json::Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/signing.json");
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// The array of a recorded base64 `serialize()` output.
fn php_array(encoded: &str) -> PhpArray {
    match unserialize(
        &base64::decode(encoded.as_bytes()),
        &Classes::new(),
        &Registry::empty(),
    ) {
        Some(Value::Array(array)) => array,
        other => panic!("not an array: {other:?}"),
    }
}

fn text(value: &serde_json::Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

#[test]
fn signatures_match_php() {
    let data = recorded().expect("tests/data/signing.json");
    let cases = data["encode"].as_array().unwrap();
    assert_ne!(0, cases.len());
    for case in cases {
        let label = format!("{} ({})", text(case, "name"), text(case, "algorithm"));
        let key = base64::decode(text(case, "key").as_bytes());
        let inner = Inner::new(hello(), returns(php_array(&text(case, "input"))));
        let serializer = SigningSerializer::new(
            Arc::new(inner),
            key,
            vec!["stdClass".to_owned()],
            Some(&text(case, "algorithm")),
        );
        let result = serializer.encode(&std_class_envelope());
        if let Some(thrown) = case.get("thrown") {
            let error = result.expect_err(&label);
            assert_eq!(text(thrown, "class"), error.class(), "{label}");
            assert_eq!(
                text(thrown, "message"),
                error.message().to_string_lossy(),
                "{label}"
            );
        } else {
            let output = serialize(&Value::Array(result.expect(&label)));
            assert_eq!(
                base64::decode(text(case, "output").as_bytes()),
                output.as_bytes(),
                "{label}"
            );
        }
    }
}

#[test]
fn decode_verdicts_match_php() {
    let data = recorded().expect("tests/data/signing.json");
    let cases = data["decode"].as_array().unwrap();
    assert_ne!(0, cases.len());
    for case in cases {
        let label = text(case, "name");
        let input = php_array(&text(case, "input"));
        let inner = Inner::new(
            Box::new(|_| Ok(std_class_envelope())),
            returns(PhpArray::new()),
        );
        let serializer = SigningSerializer::new(
            Arc::new(inner),
            "secret-key",
            vec!["stdClass".to_owned()],
            None,
        );
        let envelope = serializer.decode(&input).expect(&label);
        assert_eq!(text(case, "class"), envelope.message_class(), "{label}");
        if let Some(failure) = decoding_failure(&envelope) {
            assert_eq!(
                text(case, "message"),
                failure.message.to_string_lossy(),
                "{label}"
            );
            let previous = failure.previous.clone().expect(&label);
            assert_eq!(
                text(&case["previous"], "class"),
                previous.class(),
                "{label}"
            );
            assert_eq!(
                text(&case["previous"], "message"),
                previous.message().to_string_lossy(),
                "{label}"
            );
            assert_eq!(
                Some(&php_array(&text(case, "encoded"))),
                failure.encoded_envelope(),
                "{label}"
            );
        }
    }
}

// The tests that use messenger's `Serializer` (symfony/serializer).

#[test]
fn testDecodeRejectsUnsignedIncompleteObjectNamedAfterASignedType() {
    load();
    let serializer = create_serializer(&[DUMMY_MESSAGE]);
    let message = format!(
        "O:22:\"__PHP_Incomplete_Class\":1:{{s:27:\"__PHP_Incomplete_Class_Name\";{}}}",
        serialize(&Value::from(DUMMY_MESSAGE)).to_string_lossy()
    );
    let envelope = Envelope::new(crate::support::std_class(), vec![]);
    let body = replace(
        &serialized(envelope),
        b"O:8:\"stdClass\":0:{}",
        message.as_bytes(),
    );
    let mut encoded = PhpArray::new();
    encoded.insert("body", Value::String(addslashes(&body).into()));
    encoded.insert("headers", Value::Array(PhpArray::new()));

    let envelope = serializer.decode(&encoded).unwrap();

    let failure = decoding_failure(&envelope).expect("a MessageDecodingFailedException");
    assert_eq!(
        "Could not decode Envelope: The message cannot be an instance of \"__PHP_Incomplete_Class\".",
        failure.message.to_string_lossy()
    );
}

mod with_symfony_serializer {
    use std::sync::{Arc, LazyLock};

    use hmac::{Hmac, KeyInit, Mac};
    use php_value::serialize::serialize;
    use php_value::{PhpArray, Value, php_array};
    use symfony_messenger::Envelope;
    use symfony_messenger::exception::{ExceptionClass, MessengerException};
    use symfony_messenger::stamp::{
        BusNameStamp, DelayStamp, RedeliveryStamp, SentToFailureTransportStamp, Stamp,
    };
    use symfony_messenger::transport::serialization::{
        Serializer, SerializerInterface, SigningSerializer,
    };

    use super::{assert_invalid_signature, headers, load};
    use crate::php_serializer_test::decoding_failure;
    use crate::serializer_test::{
        CHILD_DUMMY, DUMMY, WITH_SERIALIZED_TYPE_NAME, dummy, message_of, object, stamp_header,
    };
    use crate::support::{CHILD_DUMMY_MESSAGE, DUMMY_MESSAGE};

    fn json(type_to_class_map: &[(&str, &str)]) -> Serializer {
        LazyLock::force(&DUMMY);
        LazyLock::force(&CHILD_DUMMY);
        let map = type_to_class_map
            .iter()
            .map(|(t, c)| ((*t).to_owned(), (*c).to_owned()))
            .collect();
        Serializer::new(None, "json", PhpArray::new(), map).unwrap()
    }

    fn signing(inner: Serializer, signed_types: &[&str]) -> SigningSerializer {
        load();
        SigningSerializer::new(
            Arc::new(inner),
            "secret-key",
            signed_types.iter().map(|&t| t.to_owned()).collect(),
            None,
        )
    }

    /// `createJsonSerializer($signedTypes, $typeToClassMap)`.
    fn create_json_serializer(
        signed_types: &[&str],
        type_to_class_map: &[(&str, &str)],
    ) -> SigningSerializer {
        signing(json(type_to_class_map), signed_types)
    }

    fn header(encoded: &PhpArray, name: &str) -> Option<Value> {
        headers(encoded).get(&name.into()).cloned()
    }

    fn header_text(encoded: &PhpArray, name: &str) -> String {
        match header(encoded, name) {
            Some(Value::String(s)) => s.to_string_lossy().into_owned(),
            other => panic!("no {name} header: {other:?}"),
        }
    }

    fn set_header(encoded: &mut PhpArray, name: &str, value: Value) {
        let mut h = headers(encoded);
        h.insert(name, value);
        encoded.insert("headers", Value::Array(h));
    }

    fn unset_header(encoded: &mut PhpArray, name: &str) {
        let mut h = headers(encoded);
        h.remove(&name.into());
        encoded.insert("headers", Value::Array(h));
    }

    /// `signBodyOnly()`.
    fn sign_body_only(mut encoded: PhpArray) -> PhpArray {
        let body = match encoded.get(&"body".into()) {
            Some(Value::String(body)) => body.as_bytes().to_vec(),
            _ => Vec::new(),
        };
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(b"secret-key").unwrap();
        mac.update(&body);
        let signature = mac
            .finalize()
            .into_bytes()
            .iter()
            .fold(String::new(), |mut hex, b| {
                use std::fmt::Write;
                let _ = write!(hex, "{b:02x}");
                hex
            });
        set_header(&mut encoded, "Body-Sign", Value::from(signature));
        set_header(&mut encoded, "Sign-Algo", Value::from("sha256"));
        encoded
    }

    fn hello() -> Envelope {
        Envelope::new(dummy("hello"), vec![])
    }

    fn with_bus(message: &str) -> Envelope {
        Envelope::new(
            dummy(message),
            vec![Arc::new(BusNameStamp::new("the_bus")) as Stamp],
        )
    }

    fn bus_name(envelope: &Envelope) -> Option<String> {
        envelope
            .last_of::<BusNameStamp>(BusNameStamp::CLASS)
            .map(|s| s.get_bus_name().clone())
    }

    fn text(envelope: &Envelope) -> Value {
        message_of(envelope)
    }

    #[test]
    fn testDecodeAcceptsABodyOnlySignature() {
        let inner = json(&[]);
        let encoded = sign_body_only(inner.encode(&hello()).unwrap());
        let serializer = signing(inner, &[DUMMY_MESSAGE]);

        let decoded = serializer.decode(&encoded).unwrap();

        assert!(text(&decoded).identical(&Value::from("hello")));
    }

    #[test]
    fn testDecodeAcceptsSignedHeadersInAnyOrder() {
        let serializer = create_json_serializer(&[DUMMY_MESSAGE], &[]);
        let mut encoded = serializer.encode(&with_bus("hello")).unwrap();
        let reversed: Vec<_> = headers(&encoded)
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut h = PhpArray::new();
        for (k, v) in reversed.into_iter().rev() {
            h.insert(k, v);
        }
        encoded.insert("headers", Value::Array(h));

        let decoded = serializer.decode(&encoded).unwrap();

        assert_eq!(Some("the_bus".to_owned()), bus_name(&decoded));
    }

    #[test]
    fn testDecodeAcceptsTamperedHeadersOnABodyOnlySignature() {
        let inner = json(&[]);
        let mut encoded = sign_body_only(inner.encode(&hello()).unwrap());
        set_header(&mut encoded, "type", Value::from(CHILD_DUMMY_MESSAGE));
        let serializer = signing(inner, &[DUMMY_MESSAGE]);

        // messages signed before the headers were covered keep working,
        // headers included
        let decoded = serializer.decode(&encoded).unwrap();

        assert!(decoded.get_message().instance_of(CHILD_DUMMY_MESSAGE));
    }

    #[test]
    fn testDecodeFailureOfASignedMessageCarriesTheSignedEnvelope() {
        let encoded = create_json_serializer(&[DUMMY_MESSAGE], &[("dummy", DUMMY_MESSAGE)])
            .encode(&with_bus("hello"))
            .unwrap();

        let envelope = create_json_serializer(&[DUMMY_MESSAGE], &[])
            .decode(&encoded)
            .unwrap();
        let failure = decoding_failure(&envelope).expect("a MessageDecodingFailedException");

        assert!(
            Value::Array(encoded)
                .identical(&Value::Array(failure.encoded_envelope().unwrap().clone()))
        );
        assert!(
            failure
                .message
                .to_string_lossy()
                .starts_with("Could not decode message: ")
        );
        let previous = failure.previous.clone().expect("a previous exception");
        assert!(previous.is_a("Symfony\\Component\\Serializer\\Exception\\ExceptionInterface"));
        assert_eq!(Some("the_bus".to_owned()), bus_name(&envelope));

        let decoded = create_json_serializer(&[DUMMY_MESSAGE], &[("dummy", DUMMY_MESSAGE)])
            .decode(failure.encoded_envelope().unwrap())
            .unwrap();

        assert!(text(&decoded).identical(&Value::from("hello")));
    }

    #[test]
    fn testDecodeIgnoresHeadersThatDoNotDescribeTheMessage() {
        let serializer = create_json_serializer(&[DUMMY_MESSAGE], &[]);
        let mut encoded = serializer.encode(&hello()).unwrap();
        set_header(
            &mut encoded,
            "Content-Type",
            Value::from("application/x-something-else"),
        );
        set_header(&mut encoded, "x-death", Value::from("added by the broker"));

        let decoded = serializer.decode(&encoded).unwrap();

        assert!(text(&decoded).identical(&Value::from("hello")));
    }

    #[test]
    fn testDecodeRejectsAGraftedStampHeader() {
        let serializer = create_json_serializer(&[DUMMY_MESSAGE], &[]);
        let mut encoded = serializer.encode(&hello()).unwrap();
        set_header(
            &mut encoded,
            &stamp_header(BusNameStamp::CLASS),
            Value::from("[{\"busName\":\"other_bus\"}]"),
        );

        assert_invalid_signature(&serializer.decode(&encoded).unwrap());
    }

    #[test]
    fn testDecodeRejectsAHeaderCoveringSignatureReplayedAsBodyOnly() {
        let serializer = create_json_serializer(&[DUMMY_MESSAGE], &[]);
        let encoded = serializer.encode(&hello()).unwrap();

        // the signed payload is built from public data: replay it as the
        // body of a message bearing a body-only signature
        let body = encoded.get(&"body".into()).cloned().unwrap();
        let signed = Value::Array(PhpArray::list([
            body,
            Value::Array(php_array!["type" => header(&encoded, "type").unwrap()]),
        ]));
        let signature = header_text(&encoded, "Body-Sign");
        let forged = php_array![
            "body" => Value::String(serialize(&signed)),
            "headers" => php_array![
                "type" => CHILD_DUMMY_MESSAGE,
                "Body-Sign" => &signature["v2:".len()..],
            ],
        ];

        assert_invalid_signature(&serializer.decode(&forged).unwrap());
    }

    #[test]
    fn testDecodeRejectsASignatureStrippedOfItsMarker() {
        let serializer = create_json_serializer(&[DUMMY_MESSAGE], &[]);
        let mut encoded = serializer.encode(&hello()).unwrap();
        let signature = header_text(&encoded, "Body-Sign");
        set_header(
            &mut encoded,
            "Body-Sign",
            Value::from(&signature["v2:".len()..]),
        );
        set_header(&mut encoded, "type", Value::from(CHILD_DUMMY_MESSAGE));

        assert_invalid_signature(&serializer.decode(&encoded).unwrap());
    }

    #[test]
    fn testDecodeRejectsATamperedTypeHeader() {
        let serializer = create_json_serializer(&[DUMMY_MESSAGE], &[]);
        let mut encoded = serializer.encode(&hello()).unwrap();
        set_header(&mut encoded, "type", Value::from(CHILD_DUMMY_MESSAGE));

        assert_invalid_signature(&serializer.decode(&encoded).unwrap());
    }

    #[test]
    fn testDecodeRejectsMissingSignatureForMessageWithSerializedTypeName() {
        let class = WITH_SERIALIZED_TYPE_NAME.class();
        let serializer = signing(json(&[("dummy.message", class)]), &[class]);

        let mut encoded = serializer
            .encode(&Envelope::new(
                object(&WITH_SERIALIZED_TYPE_NAME, &[("message", "hello")]),
                vec![],
            ))
            .unwrap();

        assert_eq!(Some(Value::from("dummy.message")), header(&encoded, "type"));
        assert!(header(&encoded, "Body-Sign").is_some());

        unset_header(&mut encoded, "Body-Sign");
        unset_header(&mut encoded, "Sign-Algo");

        assert_invalid_signature(&serializer.decode(&encoded).unwrap());
    }

    #[test]
    fn testDecodeRejectsMissingSignatureWhenInnerSerializerUsesTypeToClassMap() {
        let serializer = signing(json(&[("dummy.mapped", DUMMY_MESSAGE)]), &[DUMMY_MESSAGE]);

        let mut encoded = serializer.encode(&hello()).unwrap();

        assert_eq!(Some(Value::from("dummy.mapped")), header(&encoded, "type"));
        assert!(header(&encoded, "Body-Sign").is_some());

        unset_header(&mut encoded, "Body-Sign");
        unset_header(&mut encoded, "Sign-Algo");

        assert_invalid_signature(&serializer.decode(&encoded).unwrap());
    }

    /// `new MessageDecodingFailedException($message, 0, null, $encoded)`.
    fn failure_of(message: &str, encoded: PhpArray) -> MessengerException {
        MessengerException::new(ExceptionClass::MessageDecodingFailed(encoded), message)
    }

    #[test]
    fn testEncodeDoesNotSignADecodeFailureWhenNoMessageTypeRequiresSignature() {
        let signed = create_json_serializer(&[DUMMY_MESSAGE], &[])
            .encode(&hello())
            .unwrap();
        let failure = Envelope::new(
            Arc::new(failure_of("Cannot decode.", signed)),
            vec![Arc::new(BusNameStamp::new("other_bus")) as Stamp],
        );

        let encoded = create_json_serializer(&[], &[]).encode(&failure).unwrap();

        let envelope = create_json_serializer(&[DUMMY_MESSAGE], &[])
            .decode(&encoded)
            .unwrap();
        assert_invalid_signature(&envelope);
    }

    /// `provideUnverifiedMessages()`.
    fn unverified_messages() -> Vec<(&'static str, PhpArray)> {
        let forged = || {
            php_array![
                "body" => "{\"message\":\"forged\"}",
                "headers" => php_array!["type" => DUMMY_MESSAGE],
            ]
        };
        let mut invalid = forged();
        set_header(
            &mut invalid,
            "Body-Sign",
            Value::from(format!("v2:{}", "0".repeat(64))),
        );
        set_header(&mut invalid, "Sign-Algo", Value::from("sha256"));
        load();
        let another_key = SigningSerializer::new(
            Arc::new(json(&[])),
            "another-key",
            vec![DUMMY_MESSAGE.to_owned()],
            None,
        )
        .encode(&Envelope::new(dummy("forged"), vec![]))
        .unwrap();
        vec![
            ("without signature", forged()),
            ("with an invalid signature", invalid),
            ("signed with another key", another_key),
        ]
    }

    #[test]
    fn testEncodeDoesNotSignTheDecodeFailureOfAnUnverifiedMessage() {
        for (name, encoded_envelope) in unverified_messages() {
            let serializer = create_json_serializer(&[DUMMY_MESSAGE, "Throwable"], &[]);
            let failed = serializer.decode(&encoded_envelope).unwrap();
            assert!(decoding_failure(&failed).is_some(), "{name}");

            let encoded = serializer
                .encode(&failed.with([
                    Arc::new(DelayStamp::new(1000)) as Stamp,
                    Arc::new(RedeliveryStamp::new(1, None)),
                ]))
                .unwrap();

            assert!(header(&encoded, "Body-Sign").is_none(), "{name}");
            assert!(header(&encoded, "Sign-Algo").is_none(), "{name}");

            assert_invalid_signature(&serializer.decode(&encoded).unwrap());
        }
    }

    #[test]
    fn testEncodeMarksTheSignatureAsCoveringTheHeaders() {
        let serializer = create_json_serializer(&[DUMMY_MESSAGE], &[]);

        let encoded = serializer.encode(&hello()).unwrap();

        assert!(header_text(&encoded, "Body-Sign").starts_with("v2:"));
    }

    #[test]
    fn testEncodeSignsTheDecodeFailureOfASignedMessage() {
        let fixed_serializer =
            create_json_serializer(&[DUMMY_MESSAGE], &[("dummy", DUMMY_MESSAGE)]);
        let serializer = create_json_serializer(&[DUMMY_MESSAGE], &[]);
        let failed = serializer
            .decode(&fixed_serializer.encode(&with_bus("hello")).unwrap())
            .unwrap();

        let encoded = serializer
            .encode(&failed.with([
                Arc::new(SentToFailureTransportStamp::new("async")) as Stamp,
                Arc::new(DelayStamp::new(0)),
                Arc::new(RedeliveryStamp::new(0, None)),
            ]))
            .unwrap();

        let decoded_failure = serializer.decode(&encoded).unwrap();
        let failure = decoding_failure(&decoded_failure).expect("a MessageDecodingFailedException");
        assert!(
            Value::Array(encoded.clone())
                .identical(&Value::Array(failure.encoded_envelope().unwrap().clone()))
        );

        let decoded = fixed_serializer.decode(&encoded).unwrap();

        assert!(text(&decoded).identical(&Value::from("hello")));
        assert_eq!(Some("the_bus".to_owned()), bus_name(&decoded));
        assert_eq!(
            Some("async".to_owned()),
            decoded
                .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
                .map(|s| s.get_original_receiver_name().clone())
        );
        assert_eq!(
            Some(0),
            decoded
                .last_of::<RedeliveryStamp>(RedeliveryStamp::CLASS)
                .map(|s| s.get_retry_count())
        );
    }
}
