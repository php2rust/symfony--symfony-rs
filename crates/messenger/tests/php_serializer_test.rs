//! Port of Symfony\Component\Messenger\Tests\Transport\Serialization\PhpSerializerTest.php
//! and PhpSerializerWithClassNotFoundSupportTest.php (the same tests with
//! incomplete classes accepted, and one more).
//!
//! The fixtures are registered in the class table that `unserialize()`
//! reads, as PHP would have loaded them.
//!
//! Upstream: symfony/messenger Tests/Transport/Serialization/PhpSerializerTest.php Tests/Transport/Serialization/PhpSerializerWithClassNotFoundSupportTest.php Tests/Fixtures/DummyMessageEnum.php Tests/Fixtures/DummyUnloadedMessageEnum.php Tests/Fixtures/DummyStampHoldingAnObject.php Tests/Fixtures/DummyLegacySerializable.php Tests/Fixtures/DummyMessageWithLegacySerializable.php

use std::sync::{Arc, Mutex, Once};

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{
    Object, PhpArray, PhpObject, PhpString, Thrown, Value, error_handler,
};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::MessengerException;
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, DelayStamp, HandledStamp, MessageDecodingFailedStamp,
    NON_SENDABLE_STAMP_INTERFACE, RedeliveryStamp, STAMP_INTERFACE, SentToFailureTransportStamp,
    StampInterface, stamp,
};
use php2rs_rustfony_messenger::transport::serialization::classes::{
    self, declared, spl_autoload_register, spl_autoload_unregister, type_error, uninitialized,
};
use php2rs_rustfony_messenger::transport::serialization::php_serializer::addslashes;
use php2rs_rustfony_messenger::transport::serialization::{
    MessageTypeAwareSerializerInterface, PhpSerializer, SerializerInterface,
};

use crate::harness::{DUMMY_COMMAND, dummy_command};
use crate::support::{
    DUMMY_MESSAGE, SECOND_MESSAGE, THIRD_MESSAGE, envelopes_equal, second_message, third_message,
};

pub(crate) const DUMMY_MESSAGE_ENUM: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessageEnum";
const DUMMY_UNLOADED_MESSAGE_ENUM: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyUnloadedMessageEnum";
pub(crate) const DUMMY_STAMP_HOLDING_AN_OBJECT: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyStampHoldingAnObject";
const DUMMY_LEGACY_SERIALIZABLE: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyLegacySerializable";
const DUMMY_MESSAGE_WITH_LEGACY_SERIALIZABLE: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessageWithLegacySerializable";
const NON_SENDABLE_STAMP: &str = "Symfony\\Component\\Messenger\\Tests\\Transport\\Serialization\\DummyPhpSerializerNonSendableStamp";

/// `DummyMessage`, holding PHP bytes (`"\xE9"` included).
#[derive(Debug, Clone)]
pub(crate) struct DummyMessage(pub(crate) PhpString);

impl PhpObject for DummyMessage {
    fn class(&self) -> &str {
        DUMMY_MESSAGE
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

pub(crate) fn dummy_message(message: impl Into<PhpString>) -> Object {
    Arc::new(DummyMessage(message.into()))
}

/// `DummyStampHoldingAnObject`: `public readonly object $object`.
#[derive(Debug, Clone)]
pub(crate) struct DummyStampHoldingAnObject(pub(crate) Object);

impl PhpObject for DummyStampHoldingAnObject {
    fn class(&self) -> &str {
        DUMMY_STAMP_HOLDING_AN_OBJECT
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("object", Value::Object(Arc::clone(&self.0)));
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == STAMP_INTERFACE
    }
}

impl StampInterface for DummyStampHoldingAnObject {}

/// `DummyPhpSerializerNonSendableStamp`.
#[derive(Debug, Clone)]
struct NonSendableStamp;

impl PhpObject for NonSendableStamp {
    fn class(&self) -> &str {
        NON_SENDABLE_STAMP
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == STAMP_INTERFACE || class == NON_SENDABLE_STAMP_INTERFACE
    }
}

impl StampInterface for NonSendableStamp {}

/// `DummyLegacySerializable implements \Serializable`: its payload is its
/// value.
#[derive(Debug, Clone)]
struct DummyLegacySerializable(&'static str);

impl PhpObject for DummyLegacySerializable {
    fn class(&self) -> &str {
        DUMMY_LEGACY_SERIALIZABLE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn serializable(&self) -> Option<PhpString> {
        Some(PhpString::from(self.0))
    }
}

/// `DummyMessageWithLegacySerializable`: `public DummyLegacySerializable $value`.
#[derive(Debug, Clone)]
struct DummyMessageWithLegacySerializable(Object);

impl PhpObject for DummyMessageWithLegacySerializable {
    fn class(&self) -> &str {
        DUMMY_MESSAGE_WITH_LEGACY_SERIALIZABLE
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("value", Value::Object(Arc::clone(&self.0)));
        properties
    }
}

/// The fixture classes, loaded as the test file loads them in PHP.
pub(crate) fn load_fixtures() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        classes::register_class(DUMMY_MESSAGE, |properties| {
            let mut message = None;
            for (name, value) in declared(properties, DUMMY_MESSAGE) {
                if name == "message" {
                    match value {
                        Value::String(s) => message = Some(s),
                        other => {
                            return Err(type_error(DUMMY_MESSAGE, "message", "string", &other));
                        }
                    }
                }
            }
            let message = message.ok_or_else(|| uninitialized(DUMMY_MESSAGE, "message"))?;
            Ok(dummy_message(message))
        });
        classes::register_class(SECOND_MESSAGE, |_| Ok(second_message()));
        classes::register_class(THIRD_MESSAGE, |_| Ok(third_message()));
        classes::register_class(DUMMY_COMMAND, |_| Ok(dummy_command()));
        classes::register_stamp(DUMMY_STAMP_HOLDING_AN_OBJECT, |properties| {
            let mut object = None;
            for (name, value) in declared(properties, DUMMY_STAMP_HOLDING_AN_OBJECT) {
                if name == "object" {
                    match value {
                        Value::Object(o) => object = Some(o),
                        other => {
                            return Err(type_error(
                                DUMMY_STAMP_HOLDING_AN_OBJECT,
                                "object",
                                "object",
                                &other,
                            ));
                        }
                    }
                }
            }
            object
                .map(DummyStampHoldingAnObject)
                .ok_or_else(|| uninitialized(DUMMY_STAMP_HOLDING_AN_OBJECT, "object"))
        });
        classes::register_stamp(NON_SENDABLE_STAMP, |_| Ok(NonSendableStamp));
        classes::register_enum(
            DUMMY_MESSAGE_ENUM,
            vec![
                EnumCase::new(DUMMY_MESSAGE_ENUM, "A", Some(Value::from("a"))),
                EnumCase::new(DUMMY_MESSAGE_ENUM, "B", Some(Value::from("b"))),
            ],
        );
    });
}

fn enum_a() -> Object {
    load_fixtures();
    classes::enum_case(DUMMY_MESSAGE_ENUM, "A").unwrap()
}

pub(crate) fn body(text: impl Into<PhpString>) -> PhpArray {
    let mut encoded = PhpArray::new();
    encoded.insert("body", Value::String(text.into()));
    encoded
}

fn body_of(encoded: &PhpArray) -> Vec<u8> {
    match encoded.get(&"body".into()) {
        Some(Value::String(s)) => s.as_bytes().to_vec(),
        _ => panic!("no body"),
    }
}

pub(crate) fn replace(subject: &[u8], search: &[u8], with: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < subject.len() {
        if subject[i..].starts_with(search) {
            out.extend_from_slice(with);
            i += search.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

pub(crate) fn serialized(envelope: Envelope) -> Vec<u8> {
    serialize(&Value::Object(envelope.into_object()))
        .as_bytes()
        .to_vec()
}

pub(crate) fn decoding_failure(envelope: &Envelope) -> Option<MessengerException> {
    envelope
        .get_message()
        .downcast_ref::<MessengerException>()
        .filter(|e| e.encoded_envelope().is_some())
        .cloned()
}

fn message_of(envelope: &Envelope) -> String {
    decoding_failure(envelope)
        .map_or_else(String::new, |e| e.message.to_string_lossy().into_owned())
}

fn testEncodedIsDecodable(serializer: &PhpSerializer) {
    let envelope = Envelope::new(dummy_message("Hello"), vec![]);
    let encoded = serializer.encode(&envelope).unwrap();
    assert!(
        !body_of(&encoded).contains(&0),
        "Does not contain the binary characters"
    );
    assert!(envelopes_equal(
        &envelope,
        &serializer.decode(&encoded).unwrap()
    ));
}

fn testDecodingFailsWithMissingBodyKey(serializer: &PhpSerializer) {
    let envelope = serializer.decode(&PhpArray::new()).unwrap();
    assert!(decoding_failure(&envelope).is_some());
}

fn testDecodingFailsWithABodyThatIsNotAString(serializer: &PhpSerializer) {
    let mut encoded = PhpArray::new();
    encoded.insert("body", Value::Array(PhpArray::list([Value::from("foo")])));
    let envelope = serializer.decode(&encoded).unwrap();
    assert!(decoding_failure(&envelope).is_some());
}

fn testDecodingFailsWithBadFormat(serializer: &PhpSerializer) {
    let envelope = serializer.decode(&body("{\"message\": \"bar\"}")).unwrap();
    assert!(decoding_failure(&envelope).is_some());
}

fn testDecodingFailsWithBadBase64Body(serializer: &PhpSerializer) {
    let envelope = serializer.decode(&body("x")).unwrap();
    assert!(decoding_failure(&envelope).is_some());
}

fn testDecodingRejectsABodyWithCharactersOutsideTheBase64Alphabet(serializer: &PhpSerializer) {
    let encoded = serializer
        .encode(&Envelope::new(dummy_message("Hello"), vec![]))
        .unwrap();
    let mut text =
        php2rs_compatibility_tools::value::base64::encode(&body_of(&encoded)).into_bytes();
    text.push(b'!');
    let envelope = serializer.decode(&body(text)).unwrap();
    assert!(decoding_failure(&envelope).is_some());
    assert!(message_of(&envelope).contains("Could not decode the envelope body"));
}

fn testDecodingAcceptsAWrappedBase64Body(serializer: &PhpSerializer) {
    let encoded = serializer
        .encode(&Envelope::new(dummy_message("Hello"), vec![]))
        .unwrap();
    let text = php2rs_compatibility_tools::value::base64::encode(&body_of(&encoded));
    // chunk_split($body, 20, "\n")
    let mut wrapped = String::new();
    for chunk in text.as_bytes().chunks(20) {
        wrapped.push_str(&String::from_utf8_lossy(chunk));
        wrapped.push('\n');
    }
    let envelope = serializer.decode(&body(wrapped)).unwrap();
    assert_eq!(DUMMY_MESSAGE, envelope.message_class());
}

fn testDecodingFailsWithBadClass(serializer: &PhpSerializer) {
    let envelope = serializer
        .decode(&body("O:13:\"ReceivedSt0mp\":0:{}"))
        .unwrap();
    assert!(decoding_failure(&envelope).is_some());
}

fn testDecodingFailsForPropertyTypeMismatch(serializer: &PhpSerializer) {
    let mut encoded = serializer
        .encode(&Envelope::new(dummy_message("true"), vec![]))
        .unwrap();
    // Simulate a change of property type in the code base
    let changed = replace(&body_of(&encoded), b"s:4:\\\"true\\\"", b"b:1");
    encoded.insert("body", Value::String(PhpString::from(changed)));
    let envelope = serializer.decode(&encoded).unwrap();
    assert!(decoding_failure(&envelope).is_some());
}

fn testDecodingFailureKeepsTheBusNameStamp(serializer: &PhpSerializer) {
    // provideEnvelopesThatFailToDecode
    let cases: [(&str, Object, &[u8], &[u8]); 2] = [
        (
            "property type mismatch",
            dummy_message("true"),
            b"s:4:\\\"true\\\"",
            b"b:1",
        ),
        (
            "Serializable class not found",
            Arc::new(DummyMessageWithLegacySerializable(Arc::new(
                DummyLegacySerializable("15.98"),
            ))),
            b"DummyLegacySerializable",
            b"OupsyLegacySerializable",
        ),
    ];
    for (name, message, search, with) in cases {
        let mut encoded = serializer
            .encode(&Envelope::new(
                message,
                vec![
                    stamp(BusNameStamp::new("command.bus")),
                    stamp(RedeliveryStamp::new(1, None)),
                    stamp(SentToFailureTransportStamp::new("transport")),
                ],
            ))
            .unwrap();
        let changed = replace(&body_of(&encoded), search, with);
        encoded.insert("body", Value::String(PhpString::from(changed)));
        let envelope = serializer.decode(&encoded).unwrap();
        assert!(decoding_failure(&envelope).is_some(), "{name}");
        let expected = Envelope::new(
            dummy_message("unused"),
            vec![stamp(BusNameStamp::new("command.bus"))],
        );
        assert_eq!(1, envelope.all().len(), "{name}");
        assert_eq!(expected.all()[0].0, envelope.all()[0].0, "{name}");
        assert_eq!(1, envelope.all()[0].1.len(), "{name}");
        assert_eq!(
            expected.all()[0].1[0].properties(),
            envelope.all()[0].1[0].properties(),
            "{name}"
        );
    }
}

fn testDecodingFailureCanBeEncodedWhenExceptionArgumentsAreRecorded(serializer: &PhpSerializer) {
    let mut encoded = serializer
        .encode(&Envelope::new(dummy_message("true"), vec![]))
        .unwrap();
    let changed = replace(&body_of(&encoded), b"s:4:\\\"true\\\"", b"b:1");
    encoded.insert("body", Value::String(PhpString::from(changed)));
    let failed = serializer.decode(&encoded).unwrap();

    let envelope = serializer
        .decode(
            &serializer
                .encode(&failed.with_stamp(RedeliveryStamp::new(1, None)))
                .unwrap(),
        )
        .unwrap();
    let failure = decoding_failure(&envelope).unwrap();
    let original = decoding_failure(&failed).unwrap();
    assert_eq!(original.message, failure.message);
    assert_eq!(original.code, failure.code);
    assert_eq!(Some(&encoded), failure.encoded_envelope());
    assert_eq!(1, RedeliveryStamp::get_retry_count_from_envelope(&envelope));
}

fn testEncodedSkipsNonEncodeableStamps(serializer: &PhpSerializer) {
    let envelope = Envelope::new(dummy_message("Hello"), vec![stamp(NonSendableStamp)]);
    let encoded = serializer.encode(&envelope).unwrap();
    let body = body_of(&encoded);
    assert!(
        !body
            .windows(b"DummyPhpSerializerNonSendableStamp".len())
            .any(|w| w == b"DummyPhpSerializerNonSendableStamp")
    );
}

fn testEncodedHandledStampsKeepTheHandlerNamesButNotTheResults(serializer: &PhpSerializer) {
    let closure = php2rs_compatibility_tools::value::object::Closure::object(|_| Value::Null);
    let envelope = Envelope::new(
        dummy_message("Hello"),
        vec![
            stamp(HandledStamp::new(closure, "handler_a")),
            stamp(HandledStamp::new(Value::from("result"), "handler_b")),
        ],
    );
    let decoded = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap();
    let expected = [
        HandledStamp::new(Value::Null, "handler_a"),
        HandledStamp::new(Value::Null, "handler_b"),
    ];
    let actual = decoded.all_of(HandledStamp::CLASS);
    assert_eq!(2, actual.len());
    for (expected, actual) in expected.iter().zip(actual) {
        assert_eq!(expected.properties(), actual.properties());
    }
}

fn testDecodingSkipsNonSendableStamps(serializer: &PhpSerializer) {
    let envelope = serializer
        .decode(&body(addslashes(&serialized(Envelope::new(
            dummy_message("Hello"),
            vec![
                stamp(BusNameStamp::new("a")),
                stamp(NonSendableStamp),
                stamp(DelayStamp::new(1)),
                stamp(BusNameStamp::new("b")),
            ],
        )))))
        .unwrap();
    let expected = Envelope::new(
        dummy_message("Hello"),
        vec![
            stamp(BusNameStamp::new("a")),
            stamp(DelayStamp::new(1)),
            stamp(BusNameStamp::new("b")),
        ],
    );
    assert!(envelopes_equal(&expected, &envelope));
    let classes: Vec<&str> = envelope.all().iter().map(|(c, _)| c.as_str()).collect();
    assert_eq!(vec![BusNameStamp::CLASS, DelayStamp::CLASS], classes);
}

/// `serializeEnvelope($properties)`: an envelope with the given private
/// properties.
pub(crate) fn serialize_envelope(properties: &[(&str, Value)]) -> Vec<u8> {
    let mut out = format!(
        "O:{}:\"{}\":{}:{{",
        Envelope::CLASS.len(),
        Envelope::CLASS,
        properties.len()
    )
    .into_bytes();
    for (name, value) in properties {
        let key = Value::String(PhpString::from(format!("\0{}\0{name}", Envelope::CLASS)));
        out.extend_from_slice(serialize(&key).as_bytes());
        out.extend_from_slice(serialize(value).as_bytes());
    }
    out.push(b'}');
    out
}

pub(crate) fn stamps(pairs: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (class, value) in pairs {
        array.insert(class, value);
    }
    Value::Array(array)
}

pub(crate) fn list(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

pub(crate) fn object(o: Object) -> Value {
    Value::Object(o)
}

fn testDecodingFailsWhenAStampIsFiledUnderAnotherClass(serializer: &PhpSerializer) {
    let envelope = serializer
        .decode(&body(addslashes(&serialize_envelope(&[
            (
                "stamps",
                stamps(vec![(
                    BusNameStamp::CLASS,
                    list(vec![
                        object(Arc::new(BusNameStamp::new("a"))),
                        object(Arc::new(NonSendableStamp)),
                    ]),
                )]),
            ),
            ("message", object(dummy_message("Hello"))),
        ]))))
        .unwrap();
    assert!(decoding_failure(&envelope).is_some());
    assert_eq!(
        format!(
            "Could not decode Envelope: Cannot unserialize {}",
            Envelope::CLASS
        ),
        message_of(&envelope)
    );
}

fn testDecodingFailsWithMalformedEnvelopes(serializer: &PhpSerializer) {
    let hello = || object(dummy_message("Hello"));
    let cases: Vec<(&str, Vec<(&str, Value)>)> = vec![
        (
            "stamps that are not an array",
            vec![("stamps", Value::from("foo")), ("message", hello())],
        ),
        (
            "stamps that are not in arrays",
            vec![
                (
                    "stamps",
                    stamps(vec![(
                        BusNameStamp::CLASS,
                        object(Arc::new(BusNameStamp::new("a"))),
                    )]),
                ),
                ("message", hello()),
            ],
        ),
        (
            "an empty array of stamps",
            vec![
                ("stamps", stamps(vec![(BusNameStamp::CLASS, list(vec![]))])),
                ("message", hello()),
            ],
        ),
        (
            "a stamp that is not a stamp",
            vec![
                ("stamps", stamps(vec![(DUMMY_MESSAGE, list(vec![hello()]))])),
                ("message", hello()),
            ],
        ),
        ("no message", vec![("stamps", stamps(vec![]))]),
        (
            "a message that is not an object",
            vec![
                ("stamps", stamps(vec![])),
                ("message", Value::from("Hello")),
            ],
        ),
    ];
    for (case, properties) in cases {
        let envelope = serializer
            .decode(&body(addslashes(&serialize_envelope(&properties))))
            .unwrap();
        assert!(decoding_failure(&envelope).is_some(), "{case}");
        assert!(
            message_of(&envelope).starts_with("Could not decode Envelope: "),
            "{case}: {}",
            message_of(&envelope)
        );
    }
}

fn testDecodingFailsWhenThePayloadIsNotAnEnvelope(serializer: &PhpSerializer) {
    let envelope = serializer
        .decode(&body(addslashes(
            serialize(&object(dummy_message("Hello"))).as_bytes(),
        )))
        .unwrap();
    assert!(decoding_failure(&envelope).is_some());
    assert_eq!(
        "Could not decode message into an Envelope.",
        message_of(&envelope)
    );
}

/// The body of an envelope whose message is an object of the class
/// `__PHP_Incomplete_Class` that names itself a `DummyMessage`.
fn body_with_an_incomplete_message() -> Vec<u8> {
    let header = format!("O:{}:\"{DUMMY_MESSAGE}\":1:{{", DUMMY_MESSAGE.len());
    let name = serialize(&Value::from(DUMMY_MESSAGE));
    let mut incomplete =
        b"O:22:\"__PHP_Incomplete_Class\":2:{s:27:\"__PHP_Incomplete_Class_Name\";".to_vec();
    incomplete.extend_from_slice(name.as_bytes());
    let envelope = Envelope::new(dummy_message("Hello"), vec![]);
    replace(&serialized(envelope), header.as_bytes(), &incomplete)
}

#[test]
fn testDecodingFailsWhenTheBodyWritesTheMessageAsAnIncompleteObject() {
    load_fixtures();
    let serializer = PhpSerializer::new();

    let envelope = serializer
        .decode(&body(addslashes(&body_with_an_incomplete_message())))
        .unwrap();

    assert!(decoding_failure(&envelope).is_some());
    assert_eq!(
        "Could not decode Envelope: The message cannot be an instance of \"__PHP_Incomplete_Class\".",
        message_of(&envelope)
    );
}

fn testNonUtf8IsBase64Encoded(serializer: &PhpSerializer) {
    let envelope = Envelope::new(dummy_message(&b"\xE9"[..]), vec![]);
    let encoded = serializer.encode(&envelope).unwrap();
    assert!(
        std::str::from_utf8(&body_of(&encoded)).is_ok(),
        "Encodes non-UTF8 payloads"
    );
    assert!(envelopes_equal(
        &envelope,
        &serializer.decode(&encoded).unwrap()
    ));
}

fn testGetMessageType(serializer: &PhpSerializer) {
    let type_of = |envelope: Envelope| {
        serializer.get_message_type(&serializer.encode(&envelope).unwrap(), false)
    };
    assert_eq!(
        Some(DUMMY_MESSAGE.to_owned()),
        type_of(Envelope::new(dummy_message("Hello"), vec![]))
    );
    // base64-encoded body (non-UTF8 payload)
    assert_eq!(
        Some(DUMMY_MESSAGE.to_owned()),
        type_of(Envelope::new(dummy_message(&b"\xE9"[..]), vec![]))
    );
    assert_eq!(
        Some(DUMMY_MESSAGE_ENUM.to_owned()),
        type_of(Envelope::new(enum_a(), vec![]))
    );
}

/// `getMessageTypeOfBodyWithoutAutoloading($body)`: the type, checking
/// that no class was autoloaded.
fn message_type_of_body_without_autoloading(
    serializer: &PhpSerializer,
    body_text: &[u8],
) -> Option<String> {
    let requested = Arc::new(Mutex::new(Vec::<String>::new()));
    let recorder = Arc::clone(&requested);
    let id = spl_autoload_register(
        move |class: &str| {
            recorder.lock().unwrap().push(class.to_owned());
            Ok::<(), Thrown>(())
        },
        true,
    );
    let message_type = serializer.get_message_type(&body(addslashes(body_text)), false);
    spl_autoload_unregister(id);
    assert_eq!(
        Vec::<String>::new(),
        *requested.lock().unwrap(),
        "getMessageType() must not autoload any class."
    );
    message_type
}

/// `getMessageTypeWithoutAutoloading($message)`: the message put in an
/// envelope in place of a `\stdClass`.
fn message_type_without_autoloading(serializer: &PhpSerializer, message: &str) -> Option<String> {
    let envelope = serialized(Envelope::new(crate::support::std_class(), vec![]));
    let body_text = replace(&envelope, b"O:8:\"stdClass\":0:{}", message.as_bytes());
    message_type_of_body_without_autoloading(serializer, &body_text)
}

fn testGetMessageTypeDoesNotAutoloadClassesNamedByTheBody(serializer: &PhpSerializer) {
    // provideMessagesOfClassesThatAreNotLoaded
    for (name, message, expected) in [
        (
            "object",
            r#"O:25:"Unknown\Missing\ClassName":0:{}"#,
            "Unknown\\Missing\\ClassName",
        ),
        (
            "enum case",
            r#"E:33:"Unknown\Missing\EnumName:CaseName";"#,
            "Unknown\\Missing\\EnumName",
        ),
        (
            "object holding an enum case",
            r#"O:25:"Unknown\Missing\ClassName":1:{s:4:"case";E:33:"Unknown\Missing\EnumName:CaseName";}"#,
            "Unknown\\Missing\\ClassName",
        ),
    ] {
        assert_eq!(
            Some(expected.to_owned()),
            message_type_without_autoloading(serializer, message),
            "{name}"
        );
    }
}

fn testGetMessageTypeOfAnEnumWhoseClassIsNotLoadedYet(serializer: &PhpSerializer) {
    assert!(!classes::enum_exists(DUMMY_UNLOADED_MESSAGE_ENUM));
    let case = format!("{DUMMY_UNLOADED_MESSAGE_ENUM}:A");
    assert_eq!(
        Some(DUMMY_UNLOADED_MESSAGE_ENUM.to_owned()),
        message_type_without_autoloading(serializer, &format!("E:{}:\"{case}\";", case.len()))
    );
    assert!(!classes::enum_exists(DUMMY_UNLOADED_MESSAGE_ENUM));
}

fn testGetMessageTypeOfAMessageThatAStampHoldsToo(serializer: &PhpSerializer) {
    // provideMessagesThatAStampHoldsToo
    let message = dummy_message("hello");
    let body_text = serialized(Envelope::new(
        Arc::clone(&message),
        vec![stamp(DummyStampHoldingAnObject(message))],
    ));
    let a = enum_a();
    let enum_body = serialized(Envelope::new(
        Arc::clone(&a),
        vec![stamp(DummyStampHoldingAnObject(Arc::clone(&a)))],
    ));
    let a_serialized = serialize(&Value::Object(a)).as_bytes().to_vec();
    for (name, body_text, expected) in [
        (
            "carrying an enum case whose class is not loaded",
            replace(
                &body_text,
                br#"s:5:"hello""#,
                br#"E:33:"Unknown\Missing\EnumName:CaseName""#,
            ),
            DUMMY_MESSAGE,
        ),
        (
            "carrying a string that contains \"C:\"",
            replace(&body_text, br#"s:5:"hello""#, br#"s:6:"C:\foo""#),
            DUMMY_MESSAGE,
        ),
        (
            "enum case whose class is not loaded",
            replace(
                &enum_body,
                &a_serialized,
                br#"E:33:"Unknown\Missing\EnumName:CaseName";"#,
            ),
            "Unknown\\Missing\\EnumName",
        ),
    ] {
        assert_eq!(
            Some(expected.to_owned()),
            message_type_of_body_without_autoloading(serializer, &body_text),
            "{name}"
        );
    }
}

fn testGetMessageTypeWithLegacySerializableProperty(serializer: &PhpSerializer) {
    let envelope = Envelope::new(
        Arc::new(DummyMessageWithLegacySerializable(Arc::new(
            DummyLegacySerializable("15.98"),
        ))),
        vec![],
    );
    let encoded = serializer.encode(&envelope).unwrap();
    let (message_type, errors) =
        error_handler::collect(|| serializer.get_message_type(&encoded, false));
    assert_eq!(
        Some(DUMMY_MESSAGE_WITH_LEGACY_SERIALIZABLE.to_owned()),
        message_type
    );
    assert!(
        errors.is_empty(),
        "getMessageType() should not emit PHP warnings."
    );
}

fn testGetMessageTypeReturnsNullForUndeterminableBody(serializer: &PhpSerializer) {
    assert_eq!(None, serializer.get_message_type(&PhpArray::new(), false));
    assert_eq!(None, serializer.get_message_type(&body(""), false));
    assert_eq!(
        None,
        serializer.get_message_type(&body("definitely not serialized data"), false)
    );
    assert_eq!(
        None,
        serializer.get_message_type(
            &body(addslashes(serialize(&Value::Int(123)).as_bytes())),
            false
        )
    );
    assert_eq!(
        None,
        serializer.get_message_type(
            &body(addslashes(
                serialize(&object(dummy_message("Hello"))).as_bytes()
            )),
            false
        )
    );
}

/// `provideAdversarialBodies()`.
#[expect(clippy::too_many_lines, reason = "upstream's data provider")]
fn adversarial_bodies() -> Vec<(String, Vec<u8>, Option<String>)> {
    let envelope = "Symfony\\Component\\Messenger\\Envelope";
    let stamps_key = format!("s:44:\"\0{envelope}\0stamps\";");
    let message_key = format!("s:45:\"\0{envelope}\0message\";");
    let prefix = format!("O:36:\"{envelope}\"");
    let mut cases: Vec<(String, String, Option<&str>)> = vec![
        (
            "reversed property order: still finds message by key".into(),
            format!("{prefix}:2:{{{message_key}O:8:\"stdClass\":0:{{}}{stamps_key}a:0:{{}}}}"),
            Some("stdClass"),
        ),
        (
            "duplicate message keys: returns last value (PHP semantics)".into(),
            format!(
                "{prefix}:3:{{{stamps_key}a:0:{{}}{message_key}O:5:\"First\":0:{{}}{message_key}O:6:\"Second\":0:{{}}}}"
            ),
            Some("Second"),
        ),
    ];
    let enum_payload = format!("{DUMMY_MESSAGE_ENUM}:A");
    cases.push((
        "enum message: returns class name without case suffix".into(),
        format!(
            "{prefix}:2:{{{stamps_key}a:0:{{}}{message_key}E:{}:\"{enum_payload}\";}}",
            enum_payload.len()
        ),
        Some(DUMMY_MESSAGE_ENUM),
    ));
    let decoy = format!("{message_key}O:5:\"PWNED\":0:{{}}");
    let decoy_stamps = format!("a:1:{{i:0;s:{}:\"{decoy}\";}}", decoy.len());
    cases.push((
        "stamp string value containing message-key bytes: rejected as PHP rejects the malformed stamps".into(),
        format!("{prefix}:2:{{{stamps_key}{decoy_stamps}{message_key}O:6:\"Honest\":0:{{}}}}"),
        None,
    ));
    let opaque = format!("{message_key}O:8:\"PWNED999\":0:{{}}");
    let opaque_stamps = format!("a:1:{{i:0;C:6:\"FakeOp\":{}:{{{opaque}}}}}", opaque.len());
    cases.push((
        "C: opaque payload containing message-key bytes: ignored".into(),
        format!("{prefix}:2:{{{stamps_key}{opaque_stamps}{message_key}O:7:\"Honest1\":0:{{}}}}"),
        Some("Honest1"),
    ));
    let opaque_stamp = "a:1:{i:0;C:6:\"FakeOp\":2:{ok}}";
    for (label, key) in [
        (
            "private, one leading zero",
            format!("s:045:\"\0{envelope}\0message\";"),
        ),
        (
            "private, two leading zeros",
            format!("s:0045:\"\0{envelope}\0message\";"),
        ),
        (
            "protected, leading zero",
            "s:010:\"\0*\0message\";".to_owned(),
        ),
        ("public, leading zero", "s:07:\"message\";".to_owned()),
    ] {
        cases.push((
            format!("non-canonical message key length ({label}): returns the value PHP keeps"),
            format!("{prefix}:3:{{{stamps_key}{opaque_stamp}{message_key}O:6:\"First1\":0:{{}}{key}O:7:\"Second1\":0:{{}}}}"),
            Some("Second1"),
        ));
    }
    cases.push((
        "trailing garbage after envelope: rejected".into(),
        format!("{prefix}:2:{{{stamps_key}a:0:{{}}{message_key}O:8:\"stdClass\":0:{{}}}}garbage"),
        None,
    ));
    cases.push((
        "wrong declared property count vs actual pairs: rejected".into(),
        format!("{prefix}:3:{{{stamps_key}a:0:{{}}{message_key}O:8:\"stdClass\":0:{{}}}}"),
        None,
    ));
    cases.push((
        "message value is a reference to the envelope itself: safely resolves to Envelope".into(),
        format!("{prefix}:2:{{{stamps_key}a:0:{{}}{message_key}r:1;}}"),
        Some(envelope),
    ));
    cases.push((
        "message value is a reference, after a C: payload: rejected as the values that the payload unserializes are numbered too".into(),
        format!("{prefix}:2:{{{stamps_key}{opaque_stamp}{message_key}r:3;}}"),
        None,
    ));
    cases.push((
        "capital-S binary-string format (not produced by serialize()): rejected".into(),
        format!(r#"{prefix}:2:{{{stamps_key}a:0:{{}}S:45:"\00Symfony\\Component\\Messenger\\Envelope\00message";O:6:"Signed":0:{{}}}}"#),
        None,
    ));
    let with_class_name_property = |data: &str| {
        format!(
            "O:6:\"Signed\":2:{{s:27:\"__PHP_Incomplete_Class_Name\";s:8:\"stdClass\";s:4:\"data\";{data}}}"
        )
    };
    for (label, data) in [
        ("", "N;"),
        (", next to a string that contains \"C:\"", "s:2:\"C:\";"),
        (
            ", next to an enum case whose class is not loaded",
            r#"E:33:"Unknown\Missing\EnumName:CaseName";"#,
        ),
    ] {
        cases.push((
            format!("message property named like the class name of incomplete objects{label}: returns the class of the message"),
            format!("{prefix}:2:{{{stamps_key}a:0:{{}}{message_key}{}}}", with_class_name_property(data)),
            Some("Signed"),
        ));
    }
    cases.push((
        "message property named like the class name of incomplete objects, in the capital-S format: rejected".into(),
        format!(r#"{prefix}:2:{{{stamps_key}a:0:{{}}{message_key}O:6:"Signed":1:{{S:27:"__PHP_Incomplete_Class_Nam\65";s:8:"stdClass";}}}}"#),
        None,
    ));
    cases.push((
        "no message key in envelope: returns null".into(),
        format!("{prefix}:1:{{{stamps_key}a:0:{{}}}}"),
        None,
    ));
    let protected_key = "s:10:\"\0*\0message\";";
    let public_key = "s:7:\"message\";";
    cases.push((
        "protected-form message key: scanner recognizes it (PHP routes it to $message)".into(),
        format!("{prefix}:2:{{{stamps_key}a:0:{{}}{protected_key}O:8:\"stdClass\":0:{{}}}}"),
        Some("stdClass"),
    ));
    cases.push((
        "public-form message key: scanner recognizes it (PHP routes it to $message)".into(),
        format!("{prefix}:2:{{{stamps_key}a:0:{{}}{public_key}O:8:\"stdClass\":0:{{}}}}"),
        Some("stdClass"),
    ));
    cases.push((
        "private-form message key with unrelated class name: not recognized".into(),
        format!("{prefix}:2:{{{stamps_key}a:0:{{}}s:17:\"\0Unrelated\0message\";O:8:\"stdClass\":0:{{}}}}"),
        None,
    ));
    cases.push((
        "signature bypass attempt: scanner must catch the public-form last-wins override".into(),
        format!("{prefix}:3:{{{stamps_key}a:0:{{}}{message_key}O:8:\"Unsigned\":0:{{}}{public_key}O:6:\"Signed\":0:{{}}}}"),
        Some("Signed"),
    ));
    let deep = format!(
        "{}s:0:\"\";{}",
        "a:1:{i:0;".repeat(10_000),
        "}".repeat(10_000)
    );
    cases.push((
        "deeply nested stamps (DoS guard)".into(),
        format!("{prefix}:2:{{{stamps_key}{deep}{message_key}O:8:\"stdClass\":0:{{}}}}"),
        None,
    ));
    cases
        .into_iter()
        .map(|(name, body, expected)| (name, body.into_bytes(), expected.map(str::to_owned)))
        .collect()
}

fn testGetMessageTypeRejectsOrMatchesPhpForAdversarialBody(serializer: &PhpSerializer) {
    for (name, body_text, expected) in adversarial_bodies() {
        assert_eq!(
            expected,
            serializer.get_message_type(&body(addslashes(&body_text)), false),
            "{name}"
        );
    }
}

/// Each test of `PhpSerializerTest`, run by both test classes.
macro_rules! php_serializer_tests {
    ($create:expr; $($name:ident),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                load_fixtures();
                super::$name(&$create());
            }
        )*
    };
}

macro_rules! all_php_serializer_tests {
    ($create:expr) => {
        php_serializer_tests! {
            $create;
            testEncodedIsDecodable,
            testDecodingFailsWithMissingBodyKey,
            testDecodingFailsWithABodyThatIsNotAString,
            testDecodingFailsWithBadFormat,
            testDecodingFailsWithBadBase64Body,
            testDecodingRejectsABodyWithCharactersOutsideTheBase64Alphabet,
            testDecodingAcceptsAWrappedBase64Body,
            testDecodingFailsWithBadClass,
            testDecodingFailsForPropertyTypeMismatch,
            testDecodingFailureKeepsTheBusNameStamp,
            testDecodingFailureCanBeEncodedWhenExceptionArgumentsAreRecorded,
            testEncodedSkipsNonEncodeableStamps,
            testEncodedHandledStampsKeepTheHandlerNamesButNotTheResults,
            testDecodingSkipsNonSendableStamps,
            testDecodingFailsWhenAStampIsFiledUnderAnotherClass,
            testDecodingFailsWithMalformedEnvelopes,
            testDecodingFailsWhenThePayloadIsNotAnEnvelope,
            testNonUtf8IsBase64Encoded,
            testGetMessageType,
            testGetMessageTypeDoesNotAutoloadClassesNamedByTheBody,
            testGetMessageTypeOfAnEnumWhoseClassIsNotLoadedYet,
            testGetMessageTypeOfAMessageThatAStampHoldsToo,
            testGetMessageTypeWithLegacySerializableProperty,
            testGetMessageTypeReturnsNullForUndeterminableBody,
            testGetMessageTypeRejectsOrMatchesPhpForAdversarialBody,
        }
    };
}

/// `PhpSerializerTest`.
mod php_serializer {
    use super::{PhpSerializer, load_fixtures};

    all_php_serializer_tests!(PhpSerializer::new);
}

/// `PhpSerializerWithClassNotFoundSupportTest`.
mod php_serializer_with_class_not_found_support {
    use super::{
        Envelope, MessageDecodingFailedStamp, PhpSerializer, PhpString, SerializerInterface, Value,
        body_of, dummy_message, load_fixtures, replace,
    };

    fn create() -> PhpSerializer {
        let serializer = PhpSerializer::new();
        serializer.accept_php_incomplete_class();
        serializer
    }

    all_php_serializer_tests!(create);

    #[test]
    fn testDecodingFailsButCreateClassNotFound() {
        load_fixtures();
        let serializer = create();
        let mut encoded = serializer
            .encode(&Envelope::new(dummy_message("Hello"), vec![]))
            .unwrap();
        // Simulate a change in the code base
        let changed = replace(&body_of(&encoded), b"DummyMessage", b"OupsyMessage");
        encoded.insert("body", Value::String(PhpString::from(changed)));
        let envelope = serializer.decode(&encoded).unwrap();
        assert_eq!("__PHP_Incomplete_Class", envelope.message_class());
        assert!(envelope.last(MessageDecodingFailedStamp::CLASS).is_some());
    }
}
