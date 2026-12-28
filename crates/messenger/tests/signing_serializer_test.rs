//! Port of Symfony\Component\Messenger\Tests\Transport\Serialization\SigningSerializerTest.php.
//!
//! The signatures and verdicts are also checked against PHP's,
//! recorded in tests/data/signing.json.
//!
//! Upstream: symfony/messenger Tests/Transport/Serialization/SigningSerializerTest.php

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_compatibility_tools::value::{
    Object, PhpArray, PhpObject, PhpString, Thrown, Value, base64,
};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, DelayStamp, ReceivedStamp, RedeliveryStamp, Stamp,
};
use php2rs_rustfony_messenger::transport::serialization::classes::{
    self, declared, spl_autoload_register, spl_autoload_unregister,
};
use php2rs_rustfony_messenger::transport::serialization::php_serializer::addslashes;
use php2rs_rustfony_messenger::transport::serialization::{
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
    fn get_message_type(&self, encoded_envelope: &PhpArray, _: bool) -> Option<String> {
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

/// `new SigningSerializer($inner, 'secret-key', $signedTypes)`.
fn signing(inner: Arc<dyn SerializerInterface>, signed_types: &[&str]) -> SigningSerializer {
    load();
    let signed_types = signed_types.iter().map(|&t| t.to_owned()).collect();
    SigningSerializer::with_signed_message_types(inner, "secret-key", signed_types, None).unwrap()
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

/// `new SigningSerializer($inner, 'secret-key')`.
fn sign_all(inner: Arc<dyn SerializerInterface>) -> SigningSerializer {
    load();
    SigningSerializer::new(inner, "secret-key", None, false).unwrap()
}

/// `new SigningSerializer($inner, 'secret-key', 'sha256', true)`.
fn accepting_unverified(inner: Arc<dyn SerializerInterface>) -> SigningSerializer {
    load();
    SigningSerializer::new(inner, "secret-key", Some("sha256"), true).unwrap()
}

/// An inner serializer that throws `exception`, and encodes to `the-body`.
fn throwing(exception: Throwable) -> Arc<Inner> {
    Arc::new(Inner::new(
        Box::new(move |_| Err(Arc::clone(&exception))),
        returns(array(&[("body", Value::from("the-body"))])),
    ))
}

/// `new MessageDecodingFailedException('Cannot decode.')`.
fn cannot_decode() -> Throwable {
    Arc::new(MessengerException::new(
        ExceptionClass::MessageDecodingFailed(PhpArray::new()),
        "Cannot decode.",
    ))
}

/// `new Envelope(new DummyMessage('hello'), [new ReceivedStamp('async')])`.
fn received() -> Envelope {
    let stamp: Stamp = Arc::new(ReceivedStamp::new("async"));
    Envelope::new(dummy_message("hello"), vec![stamp])
}

#[test]
fn testDecodeFailureThrownByTheInnerSerializerCarriesTheSignedEnvelope() {
    let serializer = signing(throwing(cannot_decode()), &[DUMMY_MESSAGE]);
    let encoded = serializer
        .encode(&Envelope::new(dummy_message("hello"), vec![]))
        .unwrap();

    let envelope = serializer.decode(&encoded).unwrap();
    let failure = decoding_failure(&envelope).expect("a MessageDecodingFailedException");

    assert_eq!("Cannot decode.", failure.message.to_string_lossy());
    assert_eq!(Some(&encoded), failure.encoded_envelope());
}

#[test]
fn testDecodeFailureThrownByTheInnerSerializerOfAnUnverifiedMessageIsThrown() {
    let serializer = accepting_unverified(throwing(cannot_decode()));
    let encoded = serializer.encode(&received()).unwrap();

    let error = serializer.decode(&encoded).unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException"));
    assert_eq!("Cannot decode.", error.message().to_string_lossy());
}

#[test]
fn testExceptionThrownByTheInnerSerializerOfAnUnverifiedMessageIsThrownAsADecodingFailure() {
    let exception: Throwable = Arc::new(Thrown::new(
        "RuntimeException",
        "Cannot fetch the key.",
        123,
    ));
    let serializer = accepting_unverified(throwing(Arc::clone(&exception)));
    let encoded = serializer.encode(&received()).unwrap();

    let error = serializer
        .decode(&encoded)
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
        let result = SigningSerializer::with_signed_message_types(
            Arc::new(inner),
            PhpString::from(key),
            vec!["stdClass".to_owned()],
            Some(&text(case, "algorithm")),
        )
        .and_then(|serializer| serializer.encode(&std_class_envelope()));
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
        let serializer = signing(Arc::new(inner), &["stdClass"]);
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
    use std::sync::{Arc, LazyLock, Mutex};

    use hmac::{Hmac, KeyInit, Mac};
    use php2rs_compatibility_tools::value::serialize::serialize;
    use php2rs_compatibility_tools::value::{
        Object, PhpArray, PhpObject, PhpString, Thrown, Value, php_array,
    };
    use php2rs_rustfony_messenger::Envelope;
    use php2rs_rustfony_messenger::exception::{
        ExceptionClass, MessengerException, Result, Throwable, ThrowableInterface as _,
    };
    use php2rs_rustfony_messenger::stamp::{
        BusNameStamp, DelayStamp, ReceivedStamp, RedeliveryStamp, RedispatchStamp,
        SentToFailureTransportStamp, Stamp, TrustStamp,
    };
    use php2rs_rustfony_messenger::transport::serialization::classes::{
        spl_autoload_register, spl_autoload_unregister,
    };
    use php2rs_rustfony_messenger::transport::serialization::{
        MessageTypeAwareSerializerInterface, PhpSerializer, Serializer, SerializerInterface,
        SigningKeys, SigningSerializer,
    };
    use rstest::rstest;

    use super::{
        Inner, accepting_unverified, assert_invalid_signature, headers, load, sign_all, throwing,
    };
    use crate::php_serializer_test::{decoding_failure, dummy_message};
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
        super::signing(Arc::new(inner), signed_types)
    }

    /// `createSignAllSerializer(new Serializer())`.
    fn create_sign_all_serializer() -> SigningSerializer {
        sign_all(Arc::new(json(&[])))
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
        let serializer = create_sign_all_serializer();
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
        let serializer = create_sign_all_serializer();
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
        let serializer = create_sign_all_serializer();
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
        let serializer = create_sign_all_serializer();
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
        let another_key = SigningSerializer::with_signed_message_types(
            Arc::new(json(&[])),
            "another-key",
            vec![DUMMY_MESSAGE.to_owned()],
            None,
        )
        .unwrap()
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
        let serializer = create_sign_all_serializer();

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

    /// The signature of `hello` on `the_bus`, before the signed headers
    /// were listed.
    const SIGNATURE: &str = "v2:2848ec5ccbd264b23a447faa609df7def2eb2f1ff3fad580f26630025da2c3a0";

    /// `createSignAllFailureSerializer()`.
    fn create_sign_all_failure_serializer() -> SigningSerializer {
        accepting_unverified(Arc::new(json(&[])))
    }

    /// `$envelope->last(TrustStamp::class)?->isTrusted()`.
    fn is_trusted(envelope: &Envelope) -> Option<bool> {
        envelope
            .last_of::<TrustStamp>(TrustStamp::CLASS)
            .map(|stamp| stamp.is_trusted())
    }

    fn received_from(transport: &str) -> Stamp {
        Arc::new(ReceivedStamp::new(transport))
    }

    /// `new Envelope(new DummyMessage('hello'), $stamps)`.
    fn hello_with(stamps: Vec<Stamp>) -> Envelope {
        Envelope::new(dummy("hello"), stamps)
    }

    /// `signWith($encoded, $signingKey, $verified)`.
    fn sign_with(encoded: &PhpArray, signing_key: &str, verified: bool) -> PhpArray {
        load();
        let encoded = encoded.clone();
        let inner = Inner::new(
            Box::new(|_| unreachable!("not decoded")),
            Box::new(move |_| Ok(encoded.clone())),
        );
        let stamps = if verified {
            vec![]
        } else {
            vec![received_from("async")]
        };
        SigningSerializer::new(Arc::new(inner), signing_key, None, false)
            .unwrap()
            .encode(&hello_with(stamps))
            .unwrap()
    }

    /// `createTenantSerializer()`: adds headers of its own, and keeps the
    /// ones it is given.
    struct TenantSerializer {
        serializer: Serializer,
        headers: PhpArray,
        decoded_headers: Mutex<Option<PhpArray>>,
    }

    impl TenantSerializer {
        fn new(type_to_class_map: &[(&str, &str)], headers: PhpArray) -> Arc<Self> {
            Arc::new(Self {
                serializer: json(type_to_class_map),
                headers,
                decoded_headers: Mutex::new(None),
            })
        }

        fn acme() -> Arc<Self> {
            Self::new(&[], php_array!["tenant" => "acme"])
        }

        /// Whether `decode()` was given exactly these headers.
        fn assert_decoded(&self, expected: Option<&PhpArray>) {
            let decoded = self.decoded_headers.lock().unwrap().clone();
            assert_eq!(expected, decoded.as_ref());
        }
    }

    impl SerializerInterface for TenantSerializer {
        fn decode(&self, encoded_envelope: &PhpArray) -> Result<Envelope> {
            *self.decoded_headers.lock().unwrap() = Some(headers(encoded_envelope));
            self.serializer.decode(encoded_envelope)
        }

        fn encode(&self, envelope: &Envelope) -> Result<PhpArray> {
            let mut encoded = self.serializer.encode(envelope)?;
            let mut headers = headers(&encoded);
            headers.union(&self.headers);
            encoded.insert("headers", Value::Array(headers));
            Ok(encoded)
        }

        fn as_message_type_aware(&self) -> Option<&dyn MessageTypeAwareSerializerInterface> {
            Some(self)
        }
    }

    impl MessageTypeAwareSerializerInterface for TenantSerializer {
        fn get_message_type(&self, encoded_envelope: &PhpArray, _: bool) -> Option<String> {
            self.serializer.get_message_type(encoded_envelope, false)
        }
    }

    /// The messages that `decode()` and `getMessageType()` were called for.
    fn recording_inner(calls: &Arc<Mutex<Vec<&'static str>>>) -> Arc<Inner> {
        let (types, decodes) = (Arc::clone(calls), Arc::clone(calls));
        Arc::new(Inner::aware(
            Box::new(move |encoded| {
                types.lock().unwrap().push("getMessageType");
                match headers(encoded).get(&"type".into()) {
                    Some(Value::String(r#type)) => Some(r#type.to_string_lossy().into_owned()),
                    _ => None,
                }
            }),
            Box::new(move |_| {
                decodes.lock().unwrap().push("decode");
                Ok(hello())
            }),
            Box::new(|_| unreachable!("not encoded")),
        ))
    }

    #[test]
    fn testEncodeListsTheSignedHeaders() {
        let serializer = sign_all(TenantSerializer::acme());

        let encoded = serializer.encode(&with_bus("hello")).unwrap();

        assert_eq!("[\"tenant\"]", header_text(&encoded, "Sign-Headers"));
        assert_eq!("application/json", header_text(&encoded, "Content-Type"));
    }

    #[test]
    fn testEncodeListsTheSignedHeadersWithoutEscapingThem() {
        let inner = TenantSerializer::new(&[], php_array!["tenant/id" => "acme", "région" => "eu"]);
        let serializer = sign_all(inner);

        let encoded = serializer.encode(&hello()).unwrap();

        assert_eq!(
            "[\"tenant/id\",\"région\"]",
            header_text(&encoded, "Sign-Headers")
        );
        let decoded = serializer.decode(&encoded).unwrap();
        assert!(text(&decoded).identical(&Value::from("hello")));
    }

    #[test]
    fn testEncodeSignsAsBeforeTheSignedHeadersWereListedWhenOnlyTheHeadersThatDescribeTheMessageAreWritten()
     {
        let encoded = create_sign_all_serializer()
            .encode(&with_bus("hello"))
            .unwrap();

        assert_eq!(None, header(&encoded, "Sign-Headers"));
        assert_eq!(SIGNATURE, header_text(&encoded, "Body-Sign"));
    }

    type Tamper = fn(&mut PhpArray);

    #[test]
    fn testDecodeRejectsATamperedHeaderOfTheInnerSerializer() {
        let tampers: [(&str, Tamper); 5] = [
            ("changed", |encoded| {
                set_header(encoded, "tenant", Value::from("other"));
            }),
            ("removed", |encoded| unset_header(encoded, "tenant")),
            ("removed from the list of signed headers", |encoded| {
                set_header(encoded, "Sign-Headers", Value::from("[]"));
            }),
            ("nested in the list of signed headers", |encoded| {
                set_header(encoded, "Sign-Headers", Value::from("[[\"tenant\"]]"));
            }),
            ("without the list of signed headers", |encoded| {
                unset_header(encoded, "Sign-Headers");
                unset_header(encoded, "tenant");
            }),
        ];
        for (name, tamper) in tampers {
            let inner = TenantSerializer::acme();
            let serializer = sign_all(Arc::clone(&inner) as _);
            let mut encoded = serializer.encode(&hello()).unwrap();
            tamper(&mut encoded);

            let envelope = serializer.decode(&encoded).unwrap();

            assert!(decoding_failure(&envelope).is_some(), "{name}");
            assert_invalid_signature(&envelope);
            inner.assert_decoded(None);
        }
    }

    #[test]
    fn testDecodePassesOnlyTheSignedHeadersToTheInnerSerializer() {
        let inner = TenantSerializer::acme();
        let serializer = sign_all(Arc::clone(&inner) as _);
        let mut encoded = serializer.encode(&hello()).unwrap();
        set_header(&mut encoded, "x-added", Value::from("added on the way"));

        let envelope = serializer.decode(&encoded).unwrap();

        assert!(text(&envelope).identical(&Value::from("hello")));
        assert_eq!(Some(true), is_trusted(&envelope));
        inner.assert_decoded(Some(&php_array![
            "type" => DUMMY_MESSAGE,
            "Content-Type" => "application/json",
            "tenant" => "acme",
        ]));
    }

    #[test]
    fn testDecodeVerifiesAMessageWhoseTransportMovedTheContentType() {
        let inner = TenantSerializer::acme();
        let serializer = sign_all(Arc::clone(&inner) as _);
        let mut encoded = serializer.encode(&hello()).unwrap();
        unset_header(&mut encoded, "Content-Type");

        let envelope = serializer.decode(&encoded).unwrap();

        assert!(text(&envelope).identical(&Value::from("hello")));
        assert_eq!(Some(true), is_trusted(&envelope));
        inner.assert_decoded(Some(
            &php_array!["type" => DUMMY_MESSAGE, "tenant" => "acme"],
        ));
    }

    /// `hello` on `the_bus`, signed before the signed headers were listed.
    fn signed_before() -> PhpArray {
        php_array![
            "body" => "{\"message\":\"hello\"}",
            "headers" => php_array![
                "type" => DUMMY_MESSAGE,
                stamp_header(BusNameStamp::CLASS).as_str() => "[{\"busName\":\"the_bus\"}]",
                "Content-Type" => "application/json",
                "Body-Sign" => SIGNATURE,
                "Sign-Algo" => "sha256",
            ],
        ]
    }

    #[test]
    fn testDecodePassesOnlyTheSignedHeadersOfAMessageSignedBeforeTheSignedHeadersWereListed() {
        let inner = TenantSerializer::acme();
        let serializer = sign_all(Arc::clone(&inner) as _);
        let mut encoded = signed_before();
        set_header(&mut encoded, "tenant", Value::from("added on the way"));

        let envelope = serializer.decode(&encoded).unwrap();

        assert_eq!(Some("the_bus".to_owned()), bus_name(&envelope));
        assert_eq!(Some(true), is_trusted(&envelope));
        inner.assert_decoded(Some(&php_array![
            "type" => DUMMY_MESSAGE,
            stamp_header(BusNameStamp::CLASS).as_str() => "[{\"busName\":\"the_bus\"}]",
            "Content-Type" => "application/json",
        ]));
    }

    /// `new SentToFailureTransportStamp('async'), new DelayStamp(0), new RedeliveryStamp(0)`.
    fn failure_transport_stamps() -> [Stamp; 3] {
        [
            Arc::new(SentToFailureTransportStamp::new("async")),
            Arc::new(DelayStamp::new(0)),
            Arc::new(RedeliveryStamp::new(0, None)),
        ]
    }

    #[test]
    fn testDecodeFailureOfASignedMessageCarriesOnlyItsSignedHeaders() {
        let tenant = || php_array!["tenant" => "acme"];
        let mut encoded = sign_all(TenantSerializer::new(&[("dummy", DUMMY_MESSAGE)], tenant()))
            .encode(&hello())
            .unwrap();
        set_header(&mut encoded, "x-added", Value::from("added on the way"));
        let serializer = accepting_unverified(TenantSerializer::acme());

        let failed = serializer.decode(&encoded).unwrap();

        let failure = decoding_failure(&failed).expect("a MessageDecodingFailedException");
        assert_eq!(None, header(failure.encoded_envelope().unwrap(), "x-added"));

        let reencoded = serializer
            .encode(&failed.with(failure_transport_stamps()))
            .unwrap();

        assert_eq!(None, header(&reencoded, "x-added"));
        let decoded = serializer.decode(&reencoded).unwrap();
        assert_eq!(Some(true), is_trusted(&decoded));
    }

    /// `createThrowingSerializer($exception)`'s exceptions.
    fn cannot_fetch_the_key(code: i64) -> Throwable {
        Arc::new(Thrown::new(
            "RuntimeException",
            "Cannot fetch the key.",
            code,
        ))
    }

    #[rstest]
    #[case::decoding_failure(Arc::new(failure_of("Cannot fetch the key.", PhpArray::new()).with_code(123)))]
    #[case::other_exception(cannot_fetch_the_key(123))]
    fn testDecodeReturnsATrustedUnrecoverableFailureWhenTheInnerSerializerThrowsOnAVerifiedMessage(
        #[case] exception: Throwable,
    ) {
        let signed_encoded = sign_all(TenantSerializer::acme()).encode(&hello()).unwrap();
        let mut encoded = signed_encoded.clone();
        set_header(&mut encoded, "x-added", Value::from("added on the way"));
        let serializer = sign_all(throwing(Arc::clone(&exception)));

        let envelope = serializer.decode(&encoded).unwrap();
        let failure = decoding_failure(&envelope).expect("a MessageDecodingFailedException");

        assert_eq!("Cannot fetch the key.", failure.message.to_string_lossy());
        assert_eq!(Value::Int(123), failure.code());
        let previous = failure.previous.as_ref().expect("a previous exception");
        assert!(previous.is_a(ExceptionClass::UnrecoverableMessageHandling.fqcn()));
        assert!(Arc::ptr_eq(&exception, &previous.previous().unwrap()));
        assert_eq!(Some(&signed_encoded), failure.encoded_envelope());
        assert_eq!(Some(true), is_trusted(&envelope));
    }

    #[test]
    fn testDecodeReturnsAnUntrustedUnrecoverableFailureWhenTheInnerSerializerThrowsOnAMessageWithABodyOnlySignature()
     {
        let exception = cannot_fetch_the_key(0);
        let encoded = sign_body_only(json(&[]).encode(&hello()).unwrap());
        let serializer = SigningSerializer::for_message_types(
            throwing(Arc::clone(&exception)),
            "secret-key",
            vec![DUMMY_MESSAGE.to_owned()],
            None,
        )
        .unwrap();

        let envelope = serializer.decode(&encoded).unwrap();
        let failure = decoding_failure(&envelope).expect("a MessageDecodingFailedException");

        let previous = failure.previous.as_ref().expect("a previous exception");
        assert!(previous.is_a(ExceptionClass::UnrecoverableMessageHandling.fqcn()));
        assert!(Arc::ptr_eq(&exception, &previous.previous().unwrap()));
        assert_eq!(Some(&encoded), failure.encoded_envelope());
        assert_eq!(None, is_trusted(&envelope));
    }

    #[test]
    fn testSignAllSignsEveryMessage() {
        let serializer = create_sign_all_serializer();

        let encoded = serializer.encode(&hello()).unwrap();

        assert!(header_text(&encoded, "Body-Sign").starts_with("v2:"));
        assert_eq!("sha256", header_text(&encoded, "Sign-Algo"));

        let decoded = serializer.decode(&encoded).unwrap();

        assert!(text(&decoded).identical(&Value::from("hello")));
        assert_eq!(Some(true), is_trusted(&decoded));
    }

    /// `provideMessagesRefusedByATransportThatSignsEverything()`.
    fn messages_refused_by_a_transport_that_signs_everything()
    -> Vec<(&'static str, PhpArray, &'static str)> {
        let message = php_array![
            "body" => "{\"message\":\"forged\"}",
            "headers" => php_array![
                "type" => "Unknown\\Missing\\MessageClass",
                "X-Message-Stamp-Unknown\\Missing\\StampClass" => "[{}]",
                stamp_header(BusNameStamp::CLASS).as_str() => "[{\"busName\":\"the_bus\"}]",
            ],
        ];
        let signed = sign_with(&message, "secret-key", true);
        let signed_with_another_key = sign_with(&message, "another-key", true);
        let with = |encoded: &PhpArray, name: &str, value: Value| {
            let mut encoded = encoded.clone();
            set_header(&mut encoded, name, value);
            encoded
        };
        let signature = header(&signed, "Body-Sign").unwrap();
        let no_signature = "The message requires a signature but none was found.";

        vec![
            ("without signature", message.clone(), no_signature),
            (
                "with a signature that is not a string",
                with(&message, "Body-Sign", Value::Array(php_array![signature])),
                no_signature,
            ),
            (
                "signed with another key",
                signed_with_another_key.clone(),
                "Invalid message signature.",
            ),
            (
                "with a tampered type",
                with(&signed, "type", Value::from("Unknown\\Missing\\OtherClass")),
                "Invalid message signature.",
            ),
            (
                "with a body-only signature",
                sign_body_only(message.clone()),
                "The signature of the message does not cover its headers.",
            ),
            (
                "with another algorithm",
                with(&signed_with_another_key, "Sign-Algo", Value::from("md5")),
                "Expected \"sha256\" signature algorithm, \"md5\" given.",
            ),
            (
                "with an algorithm that is not a string",
                with(
                    &signed_with_another_key,
                    "Sign-Algo",
                    Value::Array(php_array!["md5"]),
                ),
                "Invalid message signature.",
            ),
            (
                "signed as unverified",
                sign_with(&message, "secret-key", false),
                "The message is signed as unverified: only a failure transport accepts it.",
            ),
        ]
    }

    #[test]
    fn testSignAllRefusesAMessageWithoutReadingIt() {
        for (name, encoded_envelope, expected_error) in
            messages_refused_by_a_transport_that_signs_everything()
        {
            let calls = Arc::default();
            let serializer = sign_all(recording_inner(&calls));
            let requested = Arc::new(Mutex::new(Vec::<String>::new()));
            let seen = Arc::clone(&requested);
            let autoloader = spl_autoload_register(
                move |class| {
                    seen.lock().unwrap().push(class.to_owned());
                    Ok(())
                },
                true,
            );

            let envelope = serializer.decode(&encoded_envelope);
            spl_autoload_unregister(autoloader);
            let envelope = envelope.unwrap();

            let requested = requested.lock().unwrap();
            assert!(
                !requested.iter().any(|class| class.starts_with("Unknown\\")),
                "{name}: {requested:?}"
            );
            assert_eq!(Vec::<&str>::new(), *calls.lock().unwrap(), "{name}");
            assert_invalid_signature(&envelope);
            let failure = decoding_failure(&envelope).unwrap();
            assert_eq!(expected_error, failure.message.to_string_lossy(), "{name}");
            assert_eq!(
                Some(&encoded_envelope),
                failure.encoded_envelope(),
                "{name}"
            );
            assert_eq!(0, envelope.all().len(), "{name}");
        }
    }

    #[test]
    fn testSignAllRefusesAnUnsignedDecodeFailureThatCarriesASignedEnvelope() {
        let serializer = sign_all(Arc::new(PhpSerializer::new()));
        let signed = serializer
            .encode(&Envelope::new(dummy_message("hello"), vec![]))
            .unwrap();
        let wrapper = PhpSerializer::new()
            .encode(&Envelope::new(
                Arc::new(failure_of("Cannot decode.", signed)),
                vec![Arc::new(BusNameStamp::new("other_bus")) as Stamp],
            ))
            .unwrap();

        let envelope = serializer.decode(&wrapper).unwrap();

        assert_invalid_signature(&envelope);
        assert_eq!(
            Some(&wrapper),
            decoding_failure(&envelope).unwrap().encoded_envelope()
        );
        assert_eq!(0, envelope.all().len());
    }

    /// `$serializer->decode($serializer->encode($envelope))`.
    fn round_trip(serializer: &dyn SerializerInterface, envelope: &Envelope) -> Envelope {
        serializer
            .decode(&serializer.encode(envelope).unwrap())
            .unwrap()
    }

    /// Asserts the signature, and whether it marks the message as verified.
    fn assert_signed(encoded: &PhpArray, expect_verified: bool) {
        assert!(header_text(encoded, "Body-Sign").starts_with("v2:"));
        let expected = (!expect_verified).then(|| Value::from("unverified"));
        assert_eq!(expected, header(encoded, "Sign-Trust"));
    }

    /// `provideEnvelopesSignedAsUnverifiedUnlessTrusted()`.
    fn envelopes_signed_as_unverified_unless_trusted(
        serializer: &SigningSerializer,
    ) -> Vec<(&'static str, Envelope, bool)> {
        let scheduled = || received_from("scheduler_default");
        let redispatched = || Arc::new(RedispatchStamp::new());
        let untrusted = || Arc::new(TrustStamp::untrusted());
        let unverified = sign_with(&json(&[]).encode(&hello()).unwrap(), "secret-key", false);
        vec![
            ("dispatched in process", hello(), true),
            (
                "verified on receipt",
                round_trip(serializer, &hello()).with([received_from("async")]),
                true,
            ),
            (
                "verified on receipt, then redispatched",
                round_trip(serializer, &hello()),
                true,
            ),
            (
                "received without verification",
                round_trip(&json(&[]), &hello()).with([received_from("async")]),
                false,
            ),
            (
                "redispatched without verification",
                hello_with(vec![untrusted()]),
                false,
            ),
            (
                // what `unserialize()` gives for the stamp of a verified message
                "received with a forged trust stamp",
                hello_with(vec![
                    received_from("async"),
                    Arc::new(TrustStamp::from_properties(&PhpArray::new()).unwrap()),
                ]),
                false,
            ),
            (
                "received signed as unverified by a failure transport",
                create_sign_all_failure_serializer()
                    .decode(&unverified)
                    .unwrap()
                    .with([received_from("failed")]),
                false,
            ),
            (
                "created in process and received from a transport that trusts it",
                hello_with(vec![scheduled(), Arc::new(TrustStamp::trusted())]),
                true,
            ),
            (
                "received from a transport that redispatches it without trusting it",
                hello_with(vec![scheduled(), redispatched()]),
                false,
            ),
            (
                "redispatched after a failed verification",
                hello_with(vec![received_from("async"), untrusted(), redispatched()]),
                false,
            ),
        ]
    }

    #[test]
    fn testSignAllSignsEveryEnvelopeAndMarksTheOnesItDidNotVerify() {
        let serializer = create_sign_all_serializer();
        for (name, envelope, expect_verified) in
            envelopes_signed_as_unverified_unless_trusted(&serializer)
        {
            let encoded = serializer.encode(&envelope).unwrap();

            assert_eq!(
                expect_verified,
                header(&encoded, "Sign-Trust").is_none(),
                "{name}"
            );
            assert_signed(&encoded, expect_verified);
            assert_eq!("sha256", header_text(&encoded, "Sign-Algo"));
        }
    }

    #[test]
    fn testSignAllSignsTheEnvelopesVerifiedPerMessageTypeAsUnverifiedUnlessTheSignatureCoveredTheHeaders()
     {
        let per_type = create_json_serializer(&[DUMMY_MESSAGE], &[]);
        let body_only = sign_body_only(json(&[]).encode(&hello()).unwrap());

        for (envelope, expect_verified) in [
            (round_trip(&per_type, &hello()), true),
            (per_type.decode(&body_only).unwrap(), false),
        ] {
            let encoded = create_sign_all_serializer()
                .encode(&envelope.with([received_from("async")]))
                .unwrap();

            assert_signed(&encoded, expect_verified);
        }
    }

    #[test]
    fn testSignAllSignsEveryDecodeFailureAndMarksTheOnesWhoseEnvelopeItDidNotVerify() {
        let encoded = json(&[]).encode(&hello()).unwrap();
        let serializer = create_sign_all_serializer();

        for (carried_envelope, expect_verified) in [
            (sign_with(&encoded, "secret-key", true), true),
            (encoded.clone(), false),
            (sign_with(&encoded, "another-key", true), false),
            (sign_body_only(encoded.clone()), false),
            (sign_with(&encoded, "secret-key", false), false),
        ] {
            let failure = failure_of("Cannot decode.", carried_envelope);
            let encoded = serializer
                .encode(&Envelope::new(Arc::new(failure), vec![]))
                .unwrap();

            assert_signed(&encoded, expect_verified);
        }
    }

    fn assert_decode_failure_of_a_message_refused_for_its_signature_is_never_signed(
        serializer: &SigningSerializer,
        encoded_envelope: &PhpArray,
    ) {
        let refused = serializer.decode(encoded_envelope).unwrap();
        assert_invalid_signature(&refused);

        let failure_serializer = create_sign_all_failure_serializer();
        let encoded = failure_serializer
            .encode(&refused.with(failure_transport_stamps()))
            .unwrap();

        for name in ["Body-Sign", "Sign-Algo", "Sign-Trust"] {
            assert_eq!(None, header(&encoded, name));
        }

        assert_invalid_signature(&failure_serializer.decode(&encoded).unwrap());
    }

    /// `['JSON' => new Serializer(), 'PHP' => new PhpSerializer()]` with
    /// `hello`, unsigned and signed as unverified.
    fn refused_messages() -> Vec<(Arc<dyn SerializerInterface>, PhpArray)> {
        load();
        let formats: [(Arc<dyn SerializerInterface>, Envelope); 2] = [
            (Arc::new(json(&[])), hello()),
            (
                Arc::new(PhpSerializer::new()),
                Envelope::new(dummy_message("hello"), vec![]),
            ),
        ];
        formats
            .into_iter()
            .flat_map(|(inner, envelope)| {
                let encoded = inner.encode(&envelope).unwrap();
                let unverified = sign_with(&encoded, "secret-key", false);
                [(Arc::clone(&inner), encoded), (inner, unverified)]
            })
            .collect()
    }

    #[test]
    fn testDecodeFailureOfAMessageRefusedForItsSignatureIsNeverSigned() {
        for (inner, encoded) in refused_messages() {
            assert_decode_failure_of_a_message_refused_for_its_signature_is_never_signed(
                &sign_all(inner),
                &encoded,
            );
        }
    }

    #[test]
    fn testDecodeFailureOfAMessageRefusedForItsSignaturePerMessageTypeIsNeverSigned() {
        for (inner, encoded) in refused_messages() {
            assert_decode_failure_of_a_message_refused_for_its_signature_is_never_signed(
                &super::signing(inner, &[DUMMY_MESSAGE]),
                &encoded,
            );
        }
    }

    #[test]
    fn testSignAllFailureTransportAcceptsAMessageSignedAsUnverified() {
        let encoded = create_sign_all_serializer()
            .encode(&hello_with(vec![received_from("async")]))
            .unwrap();

        let envelope = create_sign_all_failure_serializer()
            .decode(&encoded)
            .unwrap();

        assert!(text(&envelope).identical(&Value::from("hello")));
        assert_eq!(Some(false), is_trusted(&envelope));
    }

    #[test]
    fn testSignAllFailureTransportAcceptsAVerifiedMessageAsVerified() {
        let encoded = create_sign_all_serializer().encode(&hello()).unwrap();

        let envelope = create_sign_all_failure_serializer()
            .decode(&encoded)
            .unwrap();

        assert_eq!(Some(true), is_trusted(&envelope));
    }

    #[test]
    fn testSignAllFailureTransportAcceptsAMessageSignedAsUnverifiedWithoutReadingItsType() {
        let calls = Arc::default();
        let encoded = sign_with(&json(&[]).encode(&hello()).unwrap(), "secret-key", false);

        let envelope = accepting_unverified(recording_inner(&calls))
            .decode(&encoded)
            .unwrap();

        assert_eq!(["decode"], **calls.lock().unwrap());
        assert!(text(&envelope).identical(&Value::from("hello")));
        assert_eq!(Some(false), is_trusted(&envelope));
    }

    fn assert_unverified_mark_is_covered_by_the_signature(serializer: &SigningSerializer) {
        let verified = serializer.encode(&hello()).unwrap();
        let unverified = serializer
            .encode(&hello_with(vec![received_from("async")]))
            .unwrap();

        assert_signed(&verified, true);
        assert_signed(&unverified, false);
        assert_eq!(
            Some(true),
            is_trusted(&serializer.decode(&verified).unwrap())
        );

        let mut marked = verified;
        set_header(&mut marked, "Sign-Trust", Value::from("unverified"));
        let mut unmarked = unverified.clone();
        unset_header(&mut unmarked, "Sign-Trust");
        let mut remarked = unverified;
        set_header(&mut remarked, "Sign-Trust", Value::from("verified"));

        for tampered in [marked, unmarked, remarked] {
            assert_invalid_signature(&serializer.decode(&tampered).unwrap());
        }
    }

    #[test]
    fn testAddingOrRemovingTheUnverifiedMarkInvalidatesTheSignature() {
        assert_unverified_mark_is_covered_by_the_signature(&create_sign_all_failure_serializer());
    }

    #[test]
    fn testAddingOrRemovingTheUnverifiedMarkInvalidatesTheSignatureOfAMessageType() {
        assert_unverified_mark_is_covered_by_the_signature(&create_json_serializer(
            &[DUMMY_MESSAGE],
            &[],
        ));
    }

    fn assert_message_signed_before_the_unverified_mark_existed_counts_as_verified(
        serializer: &SigningSerializer,
    ) {
        let envelope = serializer.decode(&signed_before()).unwrap();

        assert!(text(&envelope).identical(&Value::from("hello")));
        assert_eq!(Some("the_bus".to_owned()), bus_name(&envelope));
        assert_eq!(Some(true), is_trusted(&envelope));
    }

    #[test]
    fn testMessageSignedBeforeTheUnverifiedMarkExistedCountsAsVerified() {
        for serializer in [
            create_sign_all_serializer(),
            create_sign_all_failure_serializer(),
        ] {
            assert_message_signed_before_the_unverified_mark_existed_counts_as_verified(
                &serializer,
            );
        }
    }

    #[test]
    fn testMessageSignedBeforeTheUnverifiedMarkExistedCountsAsVerifiedForAMessageType() {
        assert_message_signed_before_the_unverified_mark_existed_counts_as_verified(
            &create_json_serializer(&[DUMMY_MESSAGE], &[]),
        );
    }

    #[rstest]
    #[case::dispatched_in_process(vec![], true)]
    #[case::verified_on_receipt(
        vec![received_from("async"), Arc::new(TrustStamp::trusted()) as Stamp],
        true
    )]
    #[case::received_without_verification(vec![received_from("async")], false)]
    #[case::redispatched_without_verification(
        vec![Arc::new(TrustStamp::untrusted()) as Stamp],
        false
    )]
    #[case::created_in_process_and_received_from_a_transport_that_trusts_it(
        vec![received_from("scheduler_default"), Arc::new(TrustStamp::trusted()) as Stamp],
        true
    )]
    #[case::received_from_a_transport_that_redispatches_it_without_trusting_it(
        vec![received_from("scheduler_default"), Arc::new(RedispatchStamp::new()) as Stamp],
        false
    )]
    fn testEncodeMarksAMessageOfASignedTypeAsUnverifiedUnlessTrusted(
        #[case] stamps: Vec<Stamp>,
        #[case] expect_verified: bool,
    ) {
        let encoded = create_json_serializer(&[DUMMY_MESSAGE], &[])
            .encode(&hello_with(stamps))
            .unwrap();

        assert_signed(&encoded, expect_verified);
    }

    /// `new DummyMessageWithSerializedTypeName('hello')`.
    fn with_serialized_type_name(stamps: Vec<Stamp>) -> Envelope {
        Envelope::new(
            object(&WITH_SERIALIZED_TYPE_NAME, &[("message", "hello")]),
            stamps,
        )
    }

    #[test]
    fn testEncodeDoesNotSignAMessageOfAnUnsignedTypeEvenWhenUnverified() {
        let encoded = create_json_serializer(&[DUMMY_MESSAGE], &[])
            .encode(&with_serialized_type_name(vec![
                received_from("async"),
                Arc::new(TrustStamp::untrusted()),
            ]))
            .unwrap();

        assert_eq!(None, header(&encoded, "Body-Sign"));
        assert_eq!(None, header(&encoded, "Sign-Trust"));
    }

    #[test]
    fn testDecodeRefusesAMessageSignedAsUnverifiedWhoseTypeRequiresASignature() {
        let serializer = create_json_serializer(&[DUMMY_MESSAGE], &[]);

        let envelope = round_trip(&serializer, &hello_with(vec![received_from("async")]));

        assert_invalid_signature(&envelope);
        assert_eq!(
            format!(
                "Message \"{DUMMY_MESSAGE}\" requires a verified signature, but it is signed as unverified."
            ),
            decoding_failure(&envelope)
                .unwrap()
                .message
                .to_string_lossy()
        );
    }

    #[test]
    fn testDecodeAcceptsAMessageSignedAsUnverifiedWhoseTypeDoesNotRequireASignature() {
        let encoded = create_sign_all_serializer()
            .encode(&hello_with(vec![received_from("async")]))
            .unwrap();

        let envelope = create_json_serializer(&[CHILD_DUMMY_MESSAGE], &[])
            .decode(&encoded)
            .unwrap();

        assert!(text(&envelope).identical(&Value::from("hello")));
        assert_eq!(Some(false), is_trusted(&envelope));
    }

    #[test]
    fn testDecodeMarksOnlyASignatureThatCoversTheHeadersAsVerified() {
        let serializer = create_json_serializer(&[DUMMY_MESSAGE], &[]);
        let body_only = sign_body_only(json(&[]).encode(&hello()).unwrap());

        assert_eq!(Some(true), is_trusted(&round_trip(&serializer, &hello())));
        assert_eq!(None, is_trusted(&serializer.decode(&body_only).unwrap()));
    }

    /// `new SigningSerializer(new Serializer(), $signingKeys)`.
    fn with_keys(signing_keys: &[&str], type_to_class_map: &[(&str, &str)]) -> SigningSerializer {
        load();
        let signing_keys: Vec<Value> = signing_keys.iter().map(|&key| Value::from(key)).collect();
        let inner = Arc::new(json(type_to_class_map));
        SigningSerializer::new(inner, signing_keys, None, false).unwrap()
    }

    #[test]
    fn testEncodeSignsWithTheFirstOfSeveralKeys() {
        let encoded = with_keys(&["new-key", "old-key"], &[])
            .encode(&hello())
            .unwrap();

        let expected = with_keys(&["new-key"], &[]).encode(&hello()).unwrap();
        assert_eq!(expected, encoded);
    }

    #[test]
    fn testDecodeAcceptsASignatureFromAnyOfSeveralKeys() {
        let serializer = with_keys(&["new-key", "old-key"], &[]);
        let signed_with = |key: &str| with_keys(&[key], &[]).encode(&hello()).unwrap();

        let decoded = serializer.decode(&signed_with("old-key")).unwrap();
        assert!(text(&decoded).identical(&Value::from("hello")));

        assert_invalid_signature(&serializer.decode(&signed_with("other-key")).unwrap());
    }

    #[test]
    fn testSignAllAcceptsASignatureFromAnyOfSeveralKeys() {
        let encoded = sign_with(&json(&[]).encode(&hello()).unwrap(), "old-key", true);

        let decoded = with_keys(&["new-key", "old-key"], &[])
            .decode(&encoded)
            .unwrap();

        assert!(text(&decoded).identical(&Value::from("hello")));
        assert_eq!(Some(true), is_trusted(&decoded));
    }

    #[test]
    fn testDecodeAcceptsABodyOnlySignatureFromAnyOfSeveralKeys() {
        load();
        let serializer = SigningSerializer::with_signed_message_types(
            Arc::new(json(&[])),
            vec![Value::from("new-key"), Value::from("secret-key")],
            vec![DUMMY_MESSAGE.to_owned()],
            None,
        )
        .unwrap();

        let decoded = serializer
            .decode(&sign_body_only(json(&[]).encode(&hello()).unwrap()))
            .unwrap();

        assert!(text(&decoded).identical(&Value::from("hello")));
    }

    #[test]
    fn testEncodeSignsWithTheFirstKeyTheDecodeFailureOfAMessageSignedWithAnotherKey() {
        let type_to_class_map = [("dummy", DUMMY_MESSAGE)];
        let serializer = with_keys(&["new-key", "old-key"], &[]);
        let failed = serializer
            .decode(
                &with_keys(&["old-key"], &type_to_class_map)
                    .encode(&hello())
                    .unwrap(),
            )
            .unwrap();
        assert!(decoding_failure(&failed).is_some());

        let encoded = serializer
            .encode(&failed.with([
                Arc::new(DelayStamp::new(0)) as Stamp,
                Arc::new(RedeliveryStamp::new(0, None)),
            ]))
            .unwrap();

        let decoded = with_keys(&["new-key"], &type_to_class_map)
            .decode(&encoded)
            .unwrap();
        assert!(text(&decoded).identical(&Value::from("hello")));
    }

    fn assert_invalid_argument<T: std::fmt::Debug>(expected: &str, result: Result<T>) {
        let error = result.unwrap_err();
        assert_eq!(ExceptionClass::InvalidArgument.fqcn(), error.class());
        assert_eq!(expected, error.message().to_string_lossy());
    }

    #[test]
    fn testConstructorRejectsAnEmptyListOfKeys() {
        assert_invalid_argument(
            "At least one signing key is required.",
            SigningSerializer::new(
                Arc::new(PhpSerializer::new()),
                Vec::<Value>::new(),
                None,
                false,
            ),
        );
    }

    #[rstest]
    #[case::empty_string("".into())]
    #[case::empty_string_in_a_list(vec![Value::from("secret-key"), Value::from("")].into())]
    fn testConstructorRejectsEmptyKeys(#[case] signing_key: SigningKeys) {
        assert_invalid_argument(
            "A non-empty signing key is required.",
            SigningSerializer::new(Arc::new(PhpSerializer::new()), signing_key, None, false),
        );
    }

    /// `createEmptyLazyKey()`: a `\Stringable` that gives an empty string.
    #[derive(Debug)]
    struct EmptyLazyKey;

    impl PhpObject for EmptyLazyKey {
        fn class(&self) -> &'static str {
            "Stringable@anonymous"
        }

        fn properties(&self) -> PhpArray {
            PhpArray::new()
        }

        fn is_stringable(&self) -> bool {
            true
        }

        fn to_php_string(&self) -> Option<PhpString> {
            Some(PhpString::from(""))
        }
    }

    #[test]
    fn testEncodeRejectsAnEmptyLazyKey() {
        let key: Object = Arc::new(EmptyLazyKey);
        let serializer =
            SigningSerializer::new(Arc::new(PhpSerializer::new()), key, None, false).unwrap();

        assert_invalid_argument(
            "A non-empty signing key is required.",
            serializer.encode(&Envelope::new(dummy_message("hello"), vec![])),
        );
    }

    /// `hash_hmac('sha256', $data, $key)`.
    fn hmac_sha256(data: &[u8], key: &[u8]) -> String {
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(key).unwrap();
        mac.update(data);
        crate::support::hex(&mac.finalize().into_bytes())
    }

    #[test]
    fn testDecodeRejectsAMessageSignedWithAnEmptyLazyKey() {
        load();
        let mut encoded = PhpSerializer::new()
            .encode(&Envelope::new(dummy_message("forged"), vec![]))
            .unwrap();
        let body = encoded.get(&"body".into()).cloned().unwrap();
        let payload = Value::Array(php_array![body, PhpArray::new()]);
        let signature = hmac_sha256(
            serialize(&payload).as_bytes(),
            hmac_sha256(b"v2:", b"").as_bytes(),
        );
        encoded.insert(
            "headers",
            Value::Array(php_array!["Body-Sign" => format!("v2:{signature}").as_str()]),
        );
        let keys = vec![
            Value::from("secret-key"),
            Value::Object(Arc::new(EmptyLazyKey)),
        ];
        let serializer =
            SigningSerializer::new(Arc::new(PhpSerializer::new()), keys, None, false).unwrap();

        let error = serializer.decode(&encoded).unwrap_err();

        assert!(error.is_a(ExceptionClass::MessageDecodingFailed(PhpArray::new()).fqcn()));
        assert_eq!(
            "A non-empty signing key is required.",
            error.message().to_string_lossy()
        );
    }

    #[test]
    fn testConstructorTakesTheAlgorithmAsThirdArgument() {
        load();
        let inner = Arc::new(json(&[]));
        let serializer =
            SigningSerializer::new(inner, "secret-key", Some("sha512"), false).unwrap();

        let encoded = serializer.encode(&hello()).unwrap();

        assert_eq!("sha512", header_text(&encoded, "Sign-Algo"));
        let signature = header_text(&encoded, "Body-Sign");
        let hash = signature.strip_prefix("v2:").unwrap();
        assert_eq!(128, hash.len());
        assert!(hash.bytes().all(|byte| byte.is_ascii_hexdigit()));
        let decoded = serializer.decode(&encoded).unwrap();
        assert_eq!(Some(true), is_trusted(&decoded));
    }

    /// The deprecation notices of `callback`.
    fn deprecations<R>(callback: impl FnOnce() -> R) -> (R, Vec<String>) {
        let (result, deprecations) = symfony_deprecation_contracts::collect(callback);
        let messages = deprecations
            .into_iter()
            .map(|deprecation| String::from_utf8(deprecation.message).unwrap())
            .collect();
        (result, messages)
    }

    #[test]
    fn testPassingMessageTypesIsDeprecated() {
        load();
        let (serializer, messages) = deprecations(|| {
            SigningSerializer::with_signed_message_types(
                Arc::new(json(&[])),
                "secret-key",
                vec![DUMMY_MESSAGE.to_owned()],
                Some("sha512"),
            )
            .unwrap()
        });

        assert_eq!(
            [
                "Since symfony/messenger 8.2: Passing a list of message types to \"Symfony\\Component\\Messenger\\Transport\\Serialization\\SigningSerializer::__construct()\" is deprecated, pass the algorithm instead to sign every message."
            ],
            *messages
        );
        let encoded = serializer.encode(&hello()).unwrap();
        assert_eq!("sha512", header_text(&encoded, "Sign-Algo"));
        let encoded = serializer
            .encode(&with_serialized_type_name(vec![]))
            .unwrap();
        assert_eq!(None, header(&encoded, "Body-Sign"));
    }

    /// `SigningSerializer::forMessageTypes(new Serializer(), 'secret-key', [DummyMessage::class])`.
    fn for_dummy_messages() -> SigningSerializer {
        load();
        SigningSerializer::for_message_types(
            Arc::new(json(&[])),
            "secret-key",
            vec![DUMMY_MESSAGE.to_owned()],
            None,
        )
        .unwrap()
    }

    fn signing_per_type_is_deprecated() -> String {
        format!(
            "Since symfony/messenger 8.2: Signing only the messages that require a signature, such as \"{CHILD_DUMMY_MESSAGE}\", is deprecated. Set the \"sign\" option of their transport to sign every message. In 9.0, their handlers will refuse the messages of transports that do not sign every message."
        )
    }

    fn child() -> Envelope {
        Envelope::new(object(&CHILD_DUMMY, &[("message", "hello")]), vec![])
    }

    #[test]
    fn testSigningAMessageBecauseOfItsTypeIsDeprecated() {
        let serializer = for_dummy_messages();

        let (result, messages) = deprecations(|| serializer.encode(&child()));

        result.unwrap();
        assert_eq!([signing_per_type_is_deprecated()], *messages);
    }

    #[test]
    fn testVerifyingAMessageSignedBecauseOfItsTypeIsDeprecated() {
        let encoded = create_sign_all_serializer().encode(&child()).unwrap();
        let serializer = for_dummy_messages();

        let (envelope, messages) = deprecations(|| serializer.decode(&encoded));

        assert_eq!([signing_per_type_is_deprecated()], *messages);
        assert_eq!(Some(true), is_trusted(&envelope.unwrap()));
    }
}
