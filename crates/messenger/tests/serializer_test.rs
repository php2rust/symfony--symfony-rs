//! Port of Symfony\Component\Messenger\Tests\Transport\Serialization\SerializerTest.php.
//!
//! The fixture classes are [`ClassModel`]s: the serializer reads them
//! with reflection. A PHP exception knows the file and line where it was
//! created; here the tests give each exception the line of its `new` in
//! the upstream test.
//!
//! Upstream: symfony/messenger Tests/Transport/Serialization/SerializerTest.php

use std::sync::{Arc, LazyLock, Mutex};

use php2rs_compatibility_tools::value::reflection::{MethodInfo, Visibility};
use php2rs_compatibility_tools::value::{
    Object, PhpArray, PhpObject, PhpString, Thrown, Value, php_array,
};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{
    ExceptionClass, MessengerException, Throwable, ThrowableInterface,
};
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, ChainStamp, DeduplicateStamp, DelayStamp, DispatchOnFailureStamp,
    ErrorDetailsStamp, FailedMessageStamp, HandledStamp, NON_SENDABLE_STAMP_INTERFACE,
    ReceivedStamp, RedeliveryStamp, STAMP_INTERFACE, SerializedMessageStamp, SerializerStamp,
    Stamp, ValidationStamp,
};
use php2rs_rustfony_messenger::transport::serialization::class_model::{ClassModel, ModelObject};
use php2rs_rustfony_messenger::transport::serialization::{
    MESSENGER_SERIALIZATION_CONTEXT, Serializer, SerializerInterface,
};
use rstest::rstest;
use symfony_serializer::encoder::JsonEncoder;
use symfony_serializer::encoder::xml_encoder::XmlEncoder;
use symfony_serializer::mapping::factory::ClassMetadataFactory;
use symfony_serializer::mapping::loader::AttributeLoader;
use symfony_serializer::normalizer::{ArrayDenormalizer, ObjectNormalizer, ObjectNormalizerArgs};
use symfony_serializer::php::attribute::{self, Attribute, ClassAttributes};
use symfony_serializer::{Component, Context, SerializerComponent};
use symfony_validator::constraints::group_sequence::GroupSequence;

use crate::support::{DUMMY_MESSAGE, DUMMY_MESSAGE_INTERFACE, SECOND_MESSAGE};

const TEST_FILE: &str = "/messenger/Tests/Transport/Serialization/SerializerTest.php";
const FIXTURES: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\";
const TESTS: &str = "Symfony\\Component\\Messenger\\Tests\\Transport\\Serialization\\";
const AS_MESSAGE: &str = "Symfony\\Component\\Messenger\\Attribute\\AsMessage";
const PRIVATE: Visibility = Visibility::Private;
const PUBLIC: Visibility = Visibility::Public;

/// A class with `private string $message` promoted and `getMessage()`.
fn message_class(class: &str) -> ClassModel {
    ClassModel::new(class)
        .promoted(PRIVATE, "string", "message")
        .getter("getMessage", "string", "message")
}

pub(crate) static DUMMY: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
    message_class(DUMMY_MESSAGE)
        .implements(DUMMY_MESSAGE_INTERFACE)
        .declare()
});

pub(crate) static WITH_SERIALIZED_TYPE_NAME: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
    let class = format!("{FIXTURES}DummyMessageWithSerializedTypeName");
    attribute::declare(
        &class,
        ClassAttributes {
            class: vec![Attribute::new(
                AS_MESSAGE,
                php_array!["serializedTypeName" => "dummy.message"],
            )],
            ..ClassAttributes::default()
        },
    );
    message_class(&class).declare()
});

static WITH_INTERFACE_WITH_SERIALIZED_TYPE_NAME: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
    let interface = format!("{FIXTURES}DummyMessageInterfaceWithSerializedTypeName");
    attribute::declare(
        &interface,
        ClassAttributes {
            class: vec![Attribute::new(
                AS_MESSAGE,
                php_array!["serializedTypeName" => "dummy.interface.message"],
            )],
            ..ClassAttributes::default()
        },
    );
    message_class(&format!(
        "{FIXTURES}DummyMessageWithInterfaceWithSerializedTypeName"
    ))
    .implements(&interface)
    .declare()
});

static NON_SENDABLE_STAMP: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
    ClassModel::new(&format!("{TESTS}DummySymfonySerializerNonSendableStamp"))
        .implements(NON_SENDABLE_STAMP_INTERFACE)
        .implements(STAMP_INTERFACE)
        .declare()
});

static UPCASTED: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
    ClassModel::new(&format!("{TESTS}DummySymfonySerializerUpcastedMessage"))
        .promoted(PUBLIC, "string", "message")
        .promoted(PUBLIC, "string", "currency")
        .declare()
});

static INVALID_CONSTRUCTOR: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
    ClassModel::new(&format!("{TESTS}DummySymfonySerializerInvalidConstructor"))
        .parameter("string", "missingArgument", None)
        .method(MethodInfo::new("__construct"), |_, _| Ok(Value::Null))
        .declare()
});

static PRIVATE_CONSTRUCTOR_PROPERTY: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
    ClassModel::new(&format!(
        "{TESTS}DummyMessageWithPrivateConstructorProperty"
    ))
    .promoted(PRIVATE, "string", "secret")
    .declare()
});

static GROUPED: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
    let class = format!("{TESTS}DummySymfonySerializerGroupedMessage");
    attribute::declare(
        &class,
        ClassAttributes {
            properties: vec![(
                "message".to_owned(),
                vec![Attribute::new(
                    "Symfony\\Component\\Serializer\\Attribute\\Groups",
                    php_array![php_array!["dummy"]],
                )],
            )],
            ..ClassAttributes::default()
        },
    );
    ClassModel::new(&class)
        .property(PUBLIC, "string", "message")
        .parameter("string", "message", None)
        .declare()
});

/// `ChildDummyMessage extends DummyMessage`.
pub(crate) static CHILD_DUMMY: LazyLock<Arc<ClassModel>> = LazyLock::new(|| {
    ClassModel::new(crate::support::CHILD_DUMMY_MESSAGE)
        .extends(&DUMMY)
        .declare()
});

/// `SecondMessage`.
pub(crate) static SECOND: LazyLock<Arc<ClassModel>> =
    LazyLock::new(|| ClassModel::new(SECOND_MESSAGE).declare());

/// `ThirdMessage`.
pub(crate) static THIRD: LazyLock<Arc<ClassModel>> =
    LazyLock::new(|| ClassModel::new(crate::support::THIRD_MESSAGE).declare());

/// An object of `model` with `properties`.
pub(crate) fn object(model: &Arc<ClassModel>, properties: &[(&str, &str)]) -> Object {
    let object = ModelObject::new(Arc::clone(model));
    for (name, value) in properties {
        object.set(name, Value::from(*value));
    }
    Arc::new(object)
}

/// `new DummyMessage($message)`.
pub(crate) fn dummy(message: &str) -> Object {
    object(&DUMMY, &[("message", message)])
}

/// `assertEquals()` on two objects.
fn assert_object_equals(expected: &Object, actual: &Object) {
    assert_eq!(expected.class(), actual.class());
    assert_eq!(expected.properties(), actual.properties());
}

/// `assertEquals()` on two lists of stamps.
fn assert_stamps_equal(expected: &[Stamp], actual: &[Stamp]) {
    assert_eq!(expected.len(), actual.len(), "{expected:?} != {actual:?}");
    for (e, a) in expected.iter().zip(actual) {
        assert_eq!(e.class(), a.class());
        assert!(
            php2rs_compatibility_tools::value::compare::loose_equals(
                &Value::Array(e.properties()),
                &Value::Array(a.properties())
            ),
            "{e:?} != {a:?}"
        );
    }
}

fn stamp(stamp: impl php2rs_rustfony_messenger::stamp::StampInterface) -> Stamp {
    Arc::new(stamp)
}

fn serializer() -> Serializer {
    Serializer::new(None, "json", PhpArray::new(), Vec::new()).unwrap()
}

fn xml_serializer() -> Serializer {
    Serializer::new(None, "xml", PhpArray::new(), Vec::new()).unwrap()
}

fn with_map(map: &[(&str, &str)]) -> Serializer {
    let map = map
        .iter()
        .map(|(t, c)| ((*t).to_owned(), (*c).to_owned()))
        .collect();
    Serializer::new(None, "json", PhpArray::new(), map).unwrap()
}

fn envelope(message: Object, stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(message, stamps)
}

fn body(encoded: &PhpArray) -> String {
    match encoded.get(&"body".into()) {
        Some(Value::String(body)) => body.to_string_lossy().into_owned(),
        other => panic!("no body: {other:?}"),
    }
}

fn headers(encoded: &PhpArray) -> PhpArray {
    match encoded.get(&"headers".into()) {
        Some(Value::Array(headers)) => headers.clone(),
        other => panic!("no headers: {other:?}"),
    }
}

fn header(encoded: &PhpArray, name: &str) -> Option<Value> {
    headers(encoded).get(&name.into()).cloned()
}

pub(crate) fn stamp_header(class: &str) -> String {
    format!("X-Message-Stamp-{class}")
}

fn is_decoding_failure(envelope: &Envelope) -> bool {
    failure(envelope).is_some()
}

fn failure(envelope: &Envelope) -> Option<&MessengerException> {
    (&**envelope.get_message() as &dyn PhpObject)
        .downcast_ref::<MessengerException>()
        .filter(|e| e.encoded_envelope().is_some())
}

/// `$envelope->getMessage()->getMessage()` of a decoded message.
pub(crate) fn message_of(envelope: &Envelope) -> Value {
    php2rs_compatibility_tools::value::reflection::engine::call(
        envelope.get_message(),
        "getMessage",
        &[],
    )
    .unwrap()
}

/// `new \RuntimeException('Failure', 3, new \LogicException('Previous'))`
/// on line `line`.
fn failure_exception(line: i64) -> Throwable {
    let at = |thrown: Thrown| {
        thrown
            .with_property("file", Value::from(TEST_FILE))
            .with_property("line", Value::Int(line))
    };
    let exception = at(Thrown::new("RuntimeException", "Failure", 3))
        .append_previous(at(Thrown::new("LogicException", "Previous", 0)));
    Arc::new(exception)
}

#[test]
fn testEncodedIsDecodable() {
    let serializer = serializer();

    let decoded = serializer
        .decode(
            &serializer
                .encode(&envelope(dummy("Hello"), vec![]))
                .unwrap(),
        )
        .unwrap();

    assert_object_equals(&dummy("Hello"), decoded.get_message());
    assert_stamps_equal(
        &[stamp(SerializedMessageStamp::new(
            "{\"message\":\"Hello\"}",
        ))],
        &[decoded.last(SerializedMessageStamp::CLASS).unwrap()],
    );
}

/// `ObjectNormalizer::GROUPS`.
const GROUPS: &str = symfony_serializer::normalizer::abstract_normalizer::GROUPS;

#[test]
fn testEncodedWithStampsIsDecodable() {
    let serializer = serializer();

    let envelope = envelope(dummy("Hello"), vec![])
        .with([stamp(SerializerStamp::new(
            php_array![GROUPS => php_array!["foo"]],
        ))])
        .with([validation(&["foo", "bar"])])
        .with([stamp(DeduplicateStamp::with_options(
            "someKey",
            Some(42.0),
            true,
        ))])
        .with([stamp(SerializedMessageStamp::new(
            "{\"message\":\"Hello\"}",
        ))]);

    let decoded = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap();

    // assertEquals($envelope, $decoded)
    assert_object_equals(envelope.get_message(), decoded.get_message());
    let classes = |e: &Envelope| e.all().iter().map(|(c, _)| c.clone()).collect::<Vec<_>>();
    assert_eq!(classes(&envelope), classes(&decoded));
    for (class, stamps) in envelope.all() {
        assert_stamps_equal(stamps, decoded.all_of(class));
    }
}

/// `new SecondMessage()`.
fn second() -> Object {
    object(&SECOND, &[])
}

/// `new Envelope($message, $stamps)`, as an object.
fn enveloped(message: Object, stamps: Vec<Stamp>) -> Object {
    envelope(message, stamps).into_object()
}

fn chain(messages: impl IntoIterator<Item = Object>) -> Stamp {
    stamp(ChainStamp::new(messages).unwrap())
}

fn on_failure(message: Object) -> Stamp {
    stamp(DispatchOnFailureStamp::new(message))
}

/// `provideMessageStamps()`, for one format.
fn message_stamps() -> Vec<(&'static str, Stamp)> {
    let delay = || stamp(DelayStamp::new(1000));
    let other_bus = || stamp(BusNameStamp::new("other_bus"));
    vec![
        ("one message", chain([dummy("second")])),
        ("messages", chain([second(), dummy("third")])),
        (
            "envelopes",
            chain([
                enveloped(dummy("second"), vec![delay()]),
                enveloped(
                    second(),
                    vec![
                        other_bus(),
                        validation(&["foo"]),
                        validation(&[]),
                        validation(&["foo", "bar"]),
                    ],
                ),
                enveloped(dummy("fourth"), vec![chain([dummy("fifth")])]),
            ]),
        ),
        (
            "chain with a failure message",
            chain([enveloped(dummy("second"), vec![on_failure(second())])]),
        ),
        ("failure message", on_failure(dummy("failure"))),
        (
            "failure envelope with one stamp",
            on_failure(enveloped(second(), vec![delay()])),
        ),
        (
            "failure envelope",
            on_failure(enveloped(
                dummy("failure"),
                vec![other_bus(), validation(&["foo"]), chain([second()])],
            )),
        ),
        (
            "failed message",
            stamp(FailedMessageStamp::new(dummy("failed"))),
        ),
        (
            "failed message without properties",
            stamp(FailedMessageStamp::new(second())),
        ),
    ]
}

#[rstest]
#[case(serializer())]
#[case(xml_serializer())]
fn testEncodedWithMessageStampIsDecodable(#[case] serializer: Serializer) {
    for (name, stamp) in message_stamps() {
        let encoded = serializer
            .encode(&envelope(dummy("first"), vec![Arc::clone(&stamp)]))
            .unwrap();
        let decoded = serializer.decode(&encoded).unwrap();

        assert!(!is_decoding_failure(&decoded), "{name}: {decoded:?}");
        assert_object_equals(&dummy("first"), decoded.get_message());
        assert_stamps_equal(&[Arc::clone(&stamp)], decoded.all_of(stamp.class()));
    }
}

/// What `new Serializer()` decodes for `hello`, with a stamp header of the
/// JSON of `[$data]`.
fn decode_with_stamp_header(class: &str, data: PhpArray) -> Envelope {
    LazyLock::force(&DUMMY);
    LazyLock::force(&SECOND);
    let data = Value::Array(PhpArray::list([Value::Array(data)]));
    let header = php2rs_compatibility_tools::value::json::encode(&data, 0, 512)
        .unwrap()
        .json
        .unwrap();
    serializer()
        .decode(&php_array![
            "body" => "{\"message\":\"hello\"}",
            "headers" => php_array![
                "type" => DUMMY_MESSAGE,
                stamp_header(class) => header.as_str(),
            ],
        ])
        .unwrap()
}

/// `['type' => SecondMessage::class, 'message' => [], 'stamps' => [['type'
/// => $class, 'stamp' => $stamp]]]`.
fn second_with_stamp(class: &str, stamp: PhpArray) -> PhpArray {
    php_array![
        "type" => SECOND_MESSAGE,
        "message" => php_array![],
        "stamps" => php_array![php_array!["type" => class, "stamp" => stamp]],
    ]
}

/// `['messages' => [$message]]`.
fn chain_of(message: PhpArray) -> PhpArray {
    php_array!["messages" => php_array![message]]
}

fn assert_not_a_stamp(envelope: &Envelope) {
    assert_eq!(
        format!("Could not decode stamp: \"{DUMMY_MESSAGE}\" is not a \"{STAMP_INTERFACE}\"."),
        failure(envelope).unwrap().message.to_string_lossy()
    );
}

fn injected() -> PhpArray {
    second_with_stamp(DUMMY_MESSAGE, php_array!["message" => "injected"])
}

#[test]
fn testDecodingFailsWithAFailureMessageThatIsNotAStamp() {
    let envelope = decode_with_stamp_header(DispatchOnFailureStamp::CLASS, injected());

    assert_not_a_stamp(&envelope);
}

#[test]
fn testDecodingFailsWithAChainedMessageThatIsNotAStamp() {
    let envelope = decode_with_stamp_header(ChainStamp::CLASS, chain_of(injected()));

    assert_not_a_stamp(&envelope);
}

/// `$envelope->last(ChainStamp::class)->getMessages()`.
fn chained_messages(envelope: &Envelope) -> Vec<Object> {
    let stamp = envelope.last_of::<ChainStamp>(ChainStamp::CLASS);
    stamp.expect("a ChainStamp").get_messages().to_vec()
}

#[test]
fn testDecodingDropsTheNonSendableStampsOfAChainedMessage() {
    let message = second_with_stamp(
        ReceivedStamp::CLASS,
        php_array!["transportName" => "injected"],
    );
    let envelope = decode_with_stamp_header(ChainStamp::CLASS, chain_of(message));

    assert_eq!(DUMMY_MESSAGE, envelope.message_class());
    let messages = chained_messages(&envelope);
    let [message] = messages.as_slice() else {
        panic!("one message expected");
    };
    assert_object_equals(&second(), message);
}

#[test]
fn testDecodedChainedSerializerStampSkipsCodeAffectingContextOptions() {
    let callback = format!("{TESTS}DummySymfonySerializerCallback");
    let context = php_array![
        "callbacks" => php_array!["message" => php_array![callback.as_str(), "shout"]],
        "datetime_format" => "Y-m-d",
    ];
    let message = second_with_stamp(SerializerStamp::CLASS, php_array!["context" => context]);
    let envelope = decode_with_stamp_header(ChainStamp::CLASS, chain_of(message));

    let messages = chained_messages(&envelope);
    let message: &Envelope = messages[0].downcast_ref().unwrap();
    let stamp = message
        .last_of::<SerializerStamp>(SerializerStamp::CLASS)
        .unwrap();
    assert_eq!(
        &php_array!["datetime_format" => "Y-m-d"],
        stamp.get_context()
    );
}

#[test]
fn testTypeToClassMapAliasesDecodeToSameClassWhileEncodeUsesCanonicalName() {
    LazyLock::force(&DUMMY);
    let serializer = with_map(&[
        ("legacy.type", DUMMY_MESSAGE),
        ("current.type", DUMMY_MESSAGE),
    ]);

    for r#type in ["legacy.type", "current.type"] {
        let decoded = serializer
            .decode(&php_array![
                "body" => "{\"message\":\"Hello\"}",
                "headers" => php_array!["type" => r#type],
            ])
            .unwrap();
        assert_eq!(DUMMY_MESSAGE, decoded.message_class());
    }

    let encoded = serializer
        .encode(&envelope(dummy("Hello"), vec![]))
        .unwrap();
    assert_eq!(Some(Value::from("current.type")), header(&encoded, "type"));
}

#[test]
fn testEncodedWithErrorDetailsStampIsDecodable() {
    let serializer = Serializer::create().unwrap();

    let envelope = envelope(
        dummy("Hello"),
        vec![stamp(ErrorDetailsStamp::create(&failure_exception(76)))],
    );

    let decoded = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap();
    let stamp = decoded
        .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
        .unwrap();

    assert_eq!("RuntimeException", stamp.get_exception_class());
    assert_eq!("Failure", stamp.get_exception_message().to_string_lossy());
    let flatten = stamp.get_flatten_exception().unwrap();
    assert_eq!("RuntimeException", flatten.get_class());
    assert_eq!("Failure", flatten.get_message().to_string_lossy());
    let previous = flatten.get_previous().unwrap();
    assert_eq!("LogicException", previous.get_class());
    assert_eq!("Previous", previous.get_message().to_string_lossy());
}

#[test]
fn testEncodedWithErrorDetailsStampIsDecodableInXml() {
    let serializer = xml_serializer();

    let exception = failure_exception(94);
    let envelope = envelope(
        dummy("Hello"),
        vec![stamp(ErrorDetailsStamp::create(&exception))],
    );

    let decoded = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap();
    let stamp = decoded
        .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
        .unwrap();
    let flatten = stamp.get_flatten_exception().unwrap();

    assert_eq!("Failure", flatten.get_message().to_string_lossy());
    assert!(Value::Int(3).identical(flatten.get_code()));
    assert_eq!(&PhpArray::new(), flatten.get_headers());
    assert_eq!(1, flatten.get_trace().len());
    assert_eq!(
        Some(&Value::from(TEST_FILE)),
        flatten.get_trace()[0].get(&"file".into())
    );
    let previous = flatten.get_previous().unwrap();
    assert_eq!("Previous", previous.get_message().to_string_lossy());
    assert_eq!(1, previous.get_trace().len());
    assert!(previous.get_previous().is_none());
    assert!(stamp.equals(Some(&ErrorDetailsStamp::create(&exception))));
}

#[rstest]
#[case::json(serializer())]
#[case::xml(xml_serializer())]
fn testEncodedWithErrorDetailsStampOfAnInvalidUtf8ErrorIsDecodable(#[case] serializer: Serializer) {
    let exception = Thrown::new(
        "RuntimeException",
        b"Unexpected character (\xC3) at position 0".to_vec(),
        3,
    )
    .append_previous(Thrown::new(
        "LogicException",
        b"Previous (\xC3) failure".to_vec(),
        0,
    ));
    let exception: Throwable = Arc::new(exception);
    let envelope = envelope(
        dummy("Héllo"),
        vec![stamp(ErrorDetailsStamp::create(&exception))],
    );

    let decoded = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap();
    let stamp = decoded
        .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
        .unwrap();

    assert_object_equals(&dummy("Héllo"), decoded.get_message());
    assert_eq!("RuntimeException", stamp.get_exception_class());
    let message = "Unexpected character (\u{FFFD}) at position 0".as_bytes();
    assert_eq!(message, stamp.get_exception_message().as_bytes());
    let flatten = stamp.get_flatten_exception().unwrap();
    assert_eq!(message, flatten.get_message().as_bytes());
    assert_eq!(
        "Previous (\u{FFFD}) failure".as_bytes(),
        flatten.get_previous().unwrap().get_message().as_bytes()
    );
}

#[test]
fn testEncodedWithErrorDetailsStampWithoutFlattenExceptionIsDecodableInXml() {
    let serializer = xml_serializer();

    let exception: Throwable = Arc::new(MessengerException::new(
        ExceptionClass::RecoverableMessageHandling {
            force_retry: false,
            retry_delay: None,
        },
        "Try again",
    ));
    let envelope = envelope(
        dummy("Hello"),
        vec![stamp(ErrorDetailsStamp::create(&exception))],
    );

    let decoded = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap();
    let stamp = decoded
        .last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS)
        .unwrap();

    assert_eq!("Try again", stamp.get_exception_message().to_string_lossy());
    assert!(stamp.get_flatten_exception().is_none());
}

fn validation(groups: &[&str]) -> Stamp {
    stamp(ValidationStamp::new(Value::Array(PhpArray::list(
        groups.iter().map(|g| Value::from(*g)),
    ))))
}

#[test]
fn testEncodedWithValidationStampIsDecodableInXml() {
    let serializer = xml_serializer();

    let stamps = vec![
        validation(&["foo"]),
        validation(&[]),
        validation(&["foo", "bar"]),
    ];

    let decoded = serializer
        .decode(
            &serializer
                .encode(&envelope(dummy("Hello"), stamps.clone()))
                .unwrap(),
        )
        .unwrap();
    assert_stamps_equal(&stamps, decoded.all_of(ValidationStamp::CLASS));
}

#[test]
fn testEncodedWithGroupSequenceValidationStampIsDecodable() {
    let sequence = |groups: &[&str]| {
        stamp(ValidationStamp::new(Value::Object(Arc::new(
            GroupSequence::new(groups.iter().copied()),
        ))))
    };
    let stamps = vec![sequence(&["foo", "bar"]), sequence(&["foo"])];

    for serializer in [serializer(), xml_serializer()] {
        let decoded = serializer
            .decode(
                &serializer
                    .encode(&envelope(dummy("Hello"), stamps.clone()))
                    .unwrap(),
            )
            .unwrap();
        assert_stamps_equal(&stamps, decoded.all_of(ValidationStamp::CLASS));
    }
}

#[test]
fn testSerializedMessageStampIsUsedForEncoding() {
    let serializer = serializer();

    let encoded = serializer
        .encode(&envelope(
            dummy(""),
            vec![stamp(SerializedMessageStamp::new(
                "{\"message\":\"Hello\"}",
            ))],
        ))
        .unwrap();

    assert_eq!("{\"message\":\"Hello\"}", body(&encoded));
}

/// `new SymfonySerializer([new ObjectNormalizer()], $encoders)`.
fn symfony_serializer(encoders: Vec<Component>) -> Component {
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap();
    symfony_serializer::Serializer::new(vec![Arc::new(normalizer)], encoders, PhpArray::new())
        .unwrap()
}

fn type_only(body: &str, ty: &str) -> PhpArray {
    php_array!["body" => body, "headers" => php_array!["type" => ty]]
}

#[test]
fn testSerializedMessageStampIsUsedBySerializersThatEncodeLikeTheDecodingOne() {
    LazyLock::force(&DUMMY);
    let symfony = symfony_serializer(vec![Arc::new(JsonEncoder::default())]);
    let serializer = Serializer::new(
        Some(Arc::clone(&symfony)),
        "json",
        PhpArray::new(),
        Vec::new(),
    )
    .unwrap();

    let envelope = serializer
        .decode(&type_only("{\"message\": \"Hello\"}", DUMMY_MESSAGE))
        .unwrap();

    assert_eq!(
        "{\"message\": \"Hello\"}",
        body(&serializer.encode(&envelope).unwrap())
    );
    let other = Serializer::new(Some(symfony), "json", PhpArray::new(), Vec::new()).unwrap();
    assert_eq!(
        "{\"message\": \"Hello\"}",
        body(&other.encode(&envelope).unwrap())
    );
}

#[test]
fn testSerializedMessageStampIsNotUsedBySerializersThatEncodeDifferently() {
    LazyLock::force(&DUMMY);
    let symfony = symfony_serializer(vec![
        Arc::new(XmlEncoder::new(&PhpArray::new())),
        Arc::new(JsonEncoder::default()),
    ]);

    let envelope = Serializer::new(
        Some(Arc::clone(&symfony)),
        "json",
        PhpArray::new(),
        Vec::new(),
    )
    .unwrap()
    .decode(&type_only("{\"message\": \"Hello\"}", DUMMY_MESSAGE))
    .unwrap();

    assert_eq!(
        "{\"message\":\"Hello\"}",
        body(&serializer().encode(&envelope).unwrap())
    );
    let pretty = Serializer::new(
        Some(Arc::clone(&symfony)),
        "json",
        php_array!["json_encode_options" => 128],
        Vec::new(),
    )
    .unwrap();
    assert_eq!(
        "{\n    \"message\": \"Hello\"\n}",
        body(&pretty.encode(&envelope).unwrap())
    );

    let xml_serializer =
        Serializer::new(Some(symfony), "xml", PhpArray::new(), Vec::new()).unwrap();
    let decoded = xml_serializer
        .decode(&xml_serializer.encode(&envelope).unwrap())
        .unwrap();
    assert_object_equals(&dummy("Hello"), decoded.get_message());
}

#[test]
fn testSerializedMessageStampIsNotUsedWhenTheMessageWasReplaced() {
    LazyLock::force(&DUMMY);
    let serializer = serializer();

    let decoded = serializer
        .decode(&type_only("{\"message\": \"Hello\"}", DUMMY_MESSAGE))
        .unwrap();
    let stamps: Vec<Stamp> = decoded
        .all()
        .iter()
        .flat_map(|(_, stamps)| stamps.iter().cloned())
        .collect();

    assert_eq!(
        "{\"message\": \"Hello\"}",
        body(
            &serializer
                .encode(&decoded.with([stamp(ReceivedStamp::new("transport"))]))
                .unwrap()
        )
    );

    let upcasted = || object(&UPCASTED, &[("message", "Hello"), ("currency", "EUR")]);
    let encoded = serializer
        .encode(&envelope(upcasted(), stamps.clone()))
        .unwrap();

    assert_eq!(
        Some(Value::from(UPCASTED.class())),
        header(&encoded, "type")
    );
    assert_eq!(
        "{\"message\":\"Hello\",\"currency\":\"EUR\"}",
        body(&encoded)
    );
    assert_object_equals(
        &upcasted(),
        serializer.decode(&encoded).unwrap().get_message(),
    );

    let encoded = serializer.encode(&envelope(dummy("Bye"), stamps)).unwrap();

    assert_eq!("{\"message\":\"Bye\"}", body(&encoded));
    assert_object_equals(
        &dummy("Bye"),
        serializer.decode(&encoded).unwrap().get_message(),
    );
}

#[test]
fn testEncodedIsHavingTheBodyAndTypeHeader() {
    let serializer = serializer();

    let encoded = serializer
        .encode(&envelope(dummy("Hello"), vec![]))
        .unwrap();

    assert!(encoded.contains_key(&"body".into()));
    assert!(encoded.contains_key(&"headers".into()));
    assert_eq!(Some(Value::from(DUMMY_MESSAGE)), header(&encoded, "type"));
    assert_eq!(
        Some(Value::from("application/json")),
        header(&encoded, "Content-Type")
    );
}

#[test]
fn testGetMessageType() {
    let serializer = serializer();
    let aware = serializer.as_message_type_aware().unwrap();

    assert_eq!(
        Some(DUMMY_MESSAGE.to_owned()),
        aware.get_message_type(
            &serializer
                .encode(&envelope(dummy("Hello"), vec![]))
                .unwrap(),
            false
        )
    );
    assert_eq!(
        None,
        aware.get_message_type(&php_array!["body" => "{}"], false)
    );
    assert_eq!(
        None,
        aware.get_message_type(
            &php_array!["body" => "{}", "headers" => php_array![]],
            false
        )
    );
    assert_eq!(
        None,
        aware.get_message_type(
            &php_array!["body" => "{}", "headers" => php_array!["type" => php_array![DUMMY_MESSAGE]]],
            false
        )
    );
}

#[test]
fn testGetMessageTypeResolvesLogicalTypeViaTypeToClassMap() {
    let class = WITH_SERIALIZED_TYPE_NAME.class();
    let serializer = with_map(&[("dummy.message", class)]);

    let encoded = serializer
        .encode(&envelope(
            object(&WITH_SERIALIZED_TYPE_NAME, &[("message", "Hello")]),
            vec![],
        ))
        .unwrap();

    assert_eq!(Some(Value::from("dummy.message")), header(&encoded, "type"));
    assert_eq!(
        Some(class.to_owned()),
        serializer
            .as_message_type_aware()
            .unwrap()
            .get_message_type(&encoded, false)
    );
}

type SerializeFn =
    dyn Fn(&Value, &str, &Context) -> symfony_serializer::Result<PhpString> + Send + Sync;
type DeserializeFn =
    dyn Fn(&Value, &str, &str, &Context) -> symfony_serializer::Result<Value> + Send + Sync;

/// `createMock(SerializerInterface::class)`.
struct MockSymfony {
    serialize: Box<SerializeFn>,
    deserialize: Box<DeserializeFn>,
    calls: Mutex<(usize, usize)>,
}

impl std::fmt::Debug for MockSymfony {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MockSymfony")
    }
}

impl MockSymfony {
    fn new(
        serialize: impl Fn(&Value, &str, &Context) -> symfony_serializer::Result<PhpString>
        + Send
        + Sync
        + 'static,
        deserialize: impl Fn(&Value, &str, &str, &Context) -> symfony_serializer::Result<Value>
        + Send
        + Sync
        + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            serialize: Box::new(serialize),
            deserialize: Box::new(deserialize),
            calls: Mutex::new((0, 0)),
        })
    }

    fn calls(&self) -> (usize, usize) {
        *self.calls.lock().unwrap()
    }
}

impl symfony_serializer::SerializerInterface for MockSymfony {
    fn serialize(
        &self,
        data: &Value,
        format: &str,
        context: &Context,
    ) -> symfony_serializer::Result<PhpString> {
        self.calls.lock().unwrap().0 += 1;
        (self.serialize)(data, format, context)
    }

    fn deserialize(
        &self,
        data: &Value,
        ty: &str,
        format: &str,
        context: &Context,
    ) -> symfony_serializer::Result<Value> {
        self.calls.lock().unwrap().1 += 1;
        (self.deserialize)(data, ty, format, context)
    }
}

impl SerializerComponent for MockSymfony {
    fn debug_type(&self) -> String {
        "MockObject_SerializerInterface".to_owned()
    }

    fn as_serializer(&self) -> Option<&dyn symfony_serializer::SerializerInterface> {
        Some(self)
    }
}

fn unexpected(what: &str) -> symfony_serializer::Error {
    symfony_serializer::Error::logic(format!("unexpected call to {what}"))
}

fn same_value(a: &Value, b: &Object) -> bool {
    a.as_object()
        .is_some_and(|a| std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)))
}

#[test]
fn testUsesTheCustomFormatAndContext() {
    let message = dummy("Foo");
    let context = php_array!["foo" => "bar", MESSENGER_SERIALIZATION_CONTEXT => true];
    let (expected_message, expected_context) = (Arc::clone(&message), context.clone());
    let returned = Arc::clone(&message);
    let deserialize_context = context;
    let mock = MockSymfony::new(
        move |data, format, context| {
            assert!(same_value(data, &expected_message));
            assert_eq!("csv", format);
            assert!(
                Value::Array(context.clone()).identical(&Value::Array(expected_context.clone()))
            );
            Ok(PhpString::from("Yay"))
        },
        move |data, ty, format, context| {
            assert!(data.identical(&Value::from("Yay")));
            assert_eq!(DUMMY_MESSAGE, ty);
            assert_eq!("csv", format);
            assert!(
                Value::Array(context.clone()).identical(&Value::Array(deserialize_context.clone()))
            );
            Ok(Value::Object(Arc::clone(&returned)))
        },
    );

    let messenger = Serializer::new(
        Some(Arc::clone(&mock) as Component),
        "csv",
        php_array!["foo" => "bar"],
        Vec::new(),
    )
    .unwrap();

    let encoded = messenger
        .encode(&envelope(Arc::clone(&message), vec![]))
        .unwrap();
    let decoded = messenger.decode(&encoded).unwrap();

    assert_eq!("Yay", body(&encoded));
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(&message),
        Arc::as_ptr(decoded.get_message())
    ));
    assert_eq!((1, 1), mock.calls());
}

#[test]
fn testEncodedWithSymfonySerializerForStamps() {
    let message = dummy("test");
    let expected_message = Arc::clone(&message);
    let series = Mutex::new(0);
    let mock = MockSymfony::new(
        move |data, format, context| {
            let mut index = series.lock().unwrap();
            *index += 1;
            if *index == 3 {
                assert!(same_value(data, &expected_message));
                assert_eq!("json", format);
                assert!(
                    Value::Array(context.clone()).identical(&Value::Array(php_array![
                        "groups" => php_array!["foo"],
                        MESSENGER_SERIALIZATION_CONTEXT => true,
                    ]))
                );
            }
            Ok(PhpString::from("{}"))
        },
        |_, _, _, _| Err(unexpected("deserialize")),
    );
    let serializer = Serializer::new(
        Some(Arc::clone(&mock) as Component),
        "json",
        PhpArray::new(),
        Vec::new(),
    )
    .unwrap();

    let envelope = envelope(message, vec![])
        .with([stamp(SerializerStamp::new(
            php_array!["groups" => php_array!["foo"]],
        ))])
        .with([validation(&["foo", "bar"])]);

    let encoded = serializer.encode(&envelope).unwrap();

    assert_eq!((3, 0), mock.calls());
    assert!(encoded.contains_key(&"body".into()));
    assert!(encoded.contains_key(&"headers".into()));
    assert!(header(&encoded, "type").is_some());
    assert!(header(&encoded, &stamp_header(SerializerStamp::CLASS)).is_some());
    assert!(header(&encoded, &stamp_header(ValidationStamp::CLASS)).is_some());
}

#[test]
fn testDecodeWithSymfonySerializerStamp() {
    let series = Mutex::new(0);
    let serializer_stamp_class = format!("{}[]", SerializerStamp::CLASS);
    let mock = MockSymfony::new(
        |_, _, _| Err(unexpected("serialize")),
        move |data, ty, format, context| {
            let mut index = series.lock().unwrap();
            *index += 1;
            if *index == 1 {
                assert!(data.identical(&Value::from("[{\"context\":{\"groups\":[\"foo\"]}}]")));
                assert_eq!(serializer_stamp_class, ty);
                assert_eq!("json", format);
                assert!(
                    Value::Array(context.clone()).identical(&Value::Array(php_array![
                        MESSENGER_SERIALIZATION_CONTEXT => true
                    ]))
                );
                let model = ClassModel::of(SerializerStamp::CLASS).unwrap();
                let stamp = ModelObject::with_properties(
                    model,
                    &php_array!["context" => php_array!["groups" => php_array!["foo"]]],
                );
                return Ok(Value::Array(PhpArray::list([Value::Object(Arc::new(
                    stamp,
                ))])));
            }
            assert!(data.identical(&Value::from("{}")));
            assert_eq!(DUMMY_MESSAGE, ty);
            assert_eq!("json", format);
            assert!(
                Value::Array(context.clone()).identical(&Value::Array(php_array![
                    "groups" => php_array!["foo"],
                    MESSENGER_SERIALIZATION_CONTEXT => true,
                ]))
            );
            Ok(Value::Object(dummy("test")))
        },
    );
    let serializer = Serializer::new(
        Some(Arc::clone(&mock) as Component),
        "json",
        PhpArray::new(),
        Vec::new(),
    )
    .unwrap();

    serializer
        .decode(&php_array![
            "body" => "{}",
            "headers" => php_array![
                "type" => DUMMY_MESSAGE,
                stamp_header(SerializerStamp::CLASS) => "[{\"context\":{\"groups\":[\"foo\"]}}]",
            ],
        ])
        .unwrap();

    assert_eq!((0, 2), mock.calls());
}

/// `new SymfonySerializer([new ArrayDenormalizer(), new ObjectNormalizer(new
/// ClassMetadataFactory(new AttributeLoader()))], [new JsonEncoder()])`.
fn symfony_with_groups() -> Arc<symfony_serializer::Serializer> {
    let metadata = Arc::new(ClassMetadataFactory::new(Arc::new(
        AttributeLoader::default(),
    )));
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(metadata),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    symfony_serializer::Serializer::new(
        vec![Arc::new(ArrayDenormalizer::new()), Arc::new(normalizer)],
        vec![Arc::new(JsonEncoder::default())],
        PhpArray::new(),
    )
    .unwrap()
}

#[test]
fn testLastSerializerStampIsUsedForEncodingAndDecoding() {
    let grouped = Arc::clone(&GROUPED);
    let serializer = Serializer::new(
        Some(symfony_with_groups()),
        "json",
        PhpArray::new(),
        Vec::new(),
    )
    .unwrap();
    let groups = |group: &str| {
        stamp(SerializerStamp::new(
            php_array!["groups" => php_array![group]],
        ))
    };
    let stamps = [groups("other"), groups("dummy")];

    let encoded = serializer
        .encode(&envelope(
            object(&grouped, &[("message", "Hello")]),
            stamps.to_vec(),
        ))
        .unwrap();

    assert_eq!("{\"message\":\"Hello\"}", body(&encoded));

    let decoded = serializer.decode(&encoded).unwrap();

    assert_object_equals(
        &object(&grouped, &[("message", "Hello")]),
        decoded.get_message(),
    );
    assert_stamps_equal(&stamps, decoded.all_of(SerializerStamp::CLASS));
}

#[test]
fn testStampsIgnoreTheAttributeSelectionOfTheContext() {
    let grouped = Arc::clone(&GROUPED);
    let symfony = symfony_with_groups();
    let serializer = Serializer::new(
        Some(symfony),
        "json",
        php_array![
            "groups" => php_array!["dummy"],
            "attributes" => php_array!["message"],
            "ignored_attributes" => php_array!["busName"],
        ],
        Vec::new(),
    )
    .unwrap();

    let encoded = serializer
        .encode(&envelope(
            object(&grouped, &[("message", "Hello")]),
            vec![stamp(BusNameStamp::new("the_bus"))],
        ))
        .unwrap();

    assert_eq!("{\"message\":\"Hello\"}", body(&encoded));
    assert_eq!(
        Some(Value::from("[{\"busName\":\"the_bus\"}]")),
        header(&encoded, &stamp_header(BusNameStamp::CLASS))
    );
    assert_stamps_equal(
        &[stamp(BusNameStamp::new("the_bus"))],
        serializer
            .decode(&encoded)
            .unwrap()
            .all_of(BusNameStamp::CLASS),
    );
}

#[test]
fn testDecodingFailsWithBadFormat() {
    let envelope = serializer().decode(&type_only("{foo", "stdClass")).unwrap();

    assert!(is_decoding_failure(&envelope));
}

/// `getMissingKeyTests()`.
fn missing_key_tests() -> Vec<(&'static str, PhpArray)> {
    vec![
        (
            "no_body",
            php_array!["headers" => php_array!["type" => "bar"]],
        ),
        (
            "body_not_a_string",
            php_array!["body" => php_array!["foo"], "headers" => php_array!["type" => "bar"]],
        ),
        ("no_headers", php_array!["body" => "{}"]),
        (
            "no_headers_type",
            php_array!["body" => "{}", "headers" => php_array!["foo" => "bar"]],
        ),
        (
            "headers_type_not_a_string",
            php_array!["body" => "{}", "headers" => php_array!["type" => php_array!["bar"]]],
        ),
    ]
}

#[test]
fn testDecodingFailsWithMissingKeys() {
    for (name, data) in missing_key_tests() {
        let envelope = serializer().decode(&data).unwrap();

        assert!(is_decoding_failure(&envelope), "{name}");
    }
}

#[test]
fn testDecodingFailsWithBadClass() {
    let envelope = serializer()
        .decode(&type_only("{}", "NonExistentClass"))
        .unwrap();

    assert!(is_decoding_failure(&envelope));
}

#[test]
fn testEncodedSkipsNonEncodeableStamps() {
    let serializer = serializer();

    let envelope = envelope(
        dummy("Hello"),
        vec![Arc::new(ModelObject::new(Arc::clone(&NON_SENDABLE_STAMP))) as Stamp],
    );

    let encoded = serializer.encode(&envelope).unwrap();
    let printed = format!("{:?}", headers(&encoded));
    assert!(!printed.contains("DummySymfonySerializerNonSendableStamp"));
}

#[test]
fn testEncodedHandledStampsKeepTheHandlerNamesButNotTheResults() {
    let serializer = serializer();

    // $result->self = $result: a graph the serializer cannot encode
    let result = php2rs_compatibility_tools::value::object::StdClass::from_array(PhpArray::new());
    let result: Object = php2rs_compatibility_tools::value::value::new_object(result);
    if let Some(store) = result.property_store() {
        store.set("self", Value::Object(Arc::clone(&result)));
    }

    let envelope = envelope(
        dummy("Hello"),
        vec![
            stamp(HandledStamp::new(Value::Object(result), "handler_a")),
            stamp(HandledStamp::new(Value::from("result"), "handler_b")),
        ],
    );

    let decoded = serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap();

    assert_stamps_equal(
        &[
            stamp(HandledStamp::new(Value::Null, "handler_a")),
            stamp(HandledStamp::new(Value::Null, "handler_b")),
        ],
        decoded.all_of(HandledStamp::CLASS),
    );
}

#[test]
fn testDecodingFailedConstructorDeserialization() {
    let class = INVALID_CONSTRUCTOR.class();
    let envelope = serializer().decode(&type_only("{}", class)).unwrap();

    assert!(is_decoding_failure(&envelope));
}

#[test]
fn testDecodingStampFailedDeserialization() {
    LazyLock::force(&DUMMY);
    let envelope = serializer()
        .decode(&php_array![
            "body" => "{\"message\":\"hello\"}",
            "headers" => php_array![
                "type" => DUMMY_MESSAGE,
                stamp_header(SerializerStamp::CLASS) => "[{}]",
            ],
        ])
        .unwrap();

    assert!(is_decoding_failure(&envelope));
}

#[test]
fn testEncodeUsesTypeToClassMapForType() {
    let serializer = with_map(&[("custom.type", DUMMY_MESSAGE)]);

    let encoded = serializer
        .encode(&envelope(dummy("Hello"), vec![]))
        .unwrap();

    assert_eq!(Some(Value::from("custom.type")), header(&encoded, "type"));
}

#[test]
fn testDecodeUsesTypeToClassMapForDeserialization() {
    LazyLock::force(&DUMMY);
    let serializer = with_map(&[("custom.type", DUMMY_MESSAGE)]);

    let decoded = serializer
        .decode(&type_only("{\"message\":\"Hello\"}", "custom.type"))
        .unwrap();

    assert!(decoded.get_message().instance_of(DUMMY_MESSAGE));
    assert!(message_of(&decoded).identical(&Value::from("Hello")));
}

#[test]
fn testEncodeDecodeWithTypeToClassMap() {
    let serializer = with_map(&[("custom.type", DUMMY_MESSAGE)]);

    let encoded = serializer
        .encode(&envelope(dummy("Hello"), vec![]))
        .unwrap();

    assert_eq!(Some(Value::from("custom.type")), header(&encoded, "type"));

    let decoded = serializer.decode(&encoded).unwrap();

    assert_object_equals(&dummy("Hello"), decoded.get_message());
}

#[test]
fn testEncodeFallsBackToFqcnWhenNotInMap() {
    let serializer = with_map(&[("other.type", "SomeOtherClass")]);

    let encoded = serializer
        .encode(&envelope(dummy("Hello"), vec![]))
        .unwrap();

    assert_eq!(Some(Value::from(DUMMY_MESSAGE)), header(&encoded, "type"));
}

#[test]
fn testDecodeFallsBackToHeaderTypeWhenNotInMap() {
    LazyLock::force(&DUMMY);
    let serializer = with_map(&[("other.type", "SomeOtherClass")]);

    let decoded = serializer
        .decode(&type_only("{\"message\":\"Hello\"}", DUMMY_MESSAGE))
        .unwrap();

    assert!(decoded.get_message().instance_of(DUMMY_MESSAGE));
}

#[test]
fn testEncodeUsesSerializedTypeNameFromAttribute() {
    let encoded = serializer()
        .encode(&envelope(
            object(&WITH_SERIALIZED_TYPE_NAME, &[("message", "Hello")]),
            vec![],
        ))
        .unwrap();

    assert_eq!(Some(Value::from("dummy.message")), header(&encoded, "type"));
}

#[test]
fn testEncodeUsesSerializedTypeNameFromInterfaceAttribute() {
    let encoded = serializer()
        .encode(&envelope(
            object(
                &WITH_INTERFACE_WITH_SERIALIZED_TYPE_NAME,
                &[("message", "Hello")],
            ),
            vec![],
        ))
        .unwrap();

    assert_eq!(
        Some(Value::from("dummy.interface.message")),
        header(&encoded, "type")
    );
}

#[test]
fn testTypeToClassMapTakesPrecedenceOverAttribute() {
    let serializer = with_map(&[("map.type", WITH_SERIALIZED_TYPE_NAME.class())]);

    let encoded = serializer
        .encode(&envelope(
            object(&WITH_SERIALIZED_TYPE_NAME, &[("message", "Hello")]),
            vec![],
        ))
        .unwrap();

    assert_eq!(Some(Value::from("map.type")), header(&encoded, "type"));
}

#[test]
fn testEncodedWithAttributeIsDecodableWithMap() {
    // Encode with attribute detection (no map)
    let encoded = serializer()
        .encode(&envelope(
            object(&WITH_SERIALIZED_TYPE_NAME, &[("message", "Hello")]),
            vec![],
        ))
        .unwrap();

    assert_eq!(Some(Value::from("dummy.message")), header(&encoded, "type"));

    // Decode with map
    let mapped = with_map(&[("dummy.message", WITH_SERIALIZED_TYPE_NAME.class())]);
    let decoded = mapped.decode(&encoded).unwrap();

    assert!(
        decoded
            .get_message()
            .instance_of(WITH_SERIALIZED_TYPE_NAME.class())
    );
    assert!(message_of(&decoded).identical(&Value::from("Hello")));
}

const REDELIVERY_HEADER: &str =
    "[{\"retryCount\":2,\"redeliveredAt\":\"2026-08-03T11:47:47+00:00\"}]";

#[test]
fn testDecodingFailureKeepsDecodedStampsOnTheWrappedEnvelope() {
    let serializer = serializer();

    // a payload whose stamps decode fine but whose body cannot be
    // deserialized
    let encoded = php_array![
        "body" => "{}",
        "headers" => php_array![
            "type" => PRIVATE_CONSTRUCTOR_PROPERTY.class(),
            stamp_header(RedeliveryStamp::CLASS) => REDELIVERY_HEADER,
            "Content-Type" => "application/json",
        ],
    ];

    let envelope = serializer.decode(&encoded).unwrap();

    assert!(is_decoding_failure(&envelope));

    let redelivery = envelope.last_of::<RedeliveryStamp>(RedeliveryStamp::CLASS);
    assert!(
        redelivery.is_some(),
        "Stamps decoded from headers must be kept on the wrapper envelope, otherwise the retry counter resets on every redelivery."
    );
    assert_eq!(2, redelivery.unwrap().get_retry_count());
}

/// `provideEnvelopesThatFailToDecodeWithARedeliveryStamp()`.
fn envelopes_that_fail_to_decode_with_a_redelivery_stamp() -> Vec<(&'static str, PhpArray)> {
    let headers = php_array![
        "type" => DUMMY_MESSAGE,
        stamp_header(RedeliveryStamp::CLASS) => REDELIVERY_HEADER,
    ];
    let with = |name: &str, value: &str| {
        let mut extended = headers.clone();
        if !extended.contains_key(&name.into()) {
            extended.insert(name, Value::from(value));
        }
        extended
    };
    let mut without_type = headers.clone();
    without_type.remove(&"type".into());
    vec![
        (
            "empty body",
            php_array!["body" => "", "headers" => headers.clone()],
        ),
        (
            "body \"0\"",
            php_array!["body" => "0", "headers" => headers.clone()],
        ),
        (
            "no type header",
            php_array!["body" => "{\"message\":\"hello\"}", "headers" => without_type],
        ),
        (
            "stamp class not found",
            php_array![
                "body" => "{\"message\":\"hello\"}",
                "headers" => with("X-Message-Stamp-App\\NonExistentStamp", "[{}]"),
            ],
        ),
        (
            "stamp header that is not a stamp",
            php_array![
                "body" => "{\"message\":\"hello\"}",
                "headers" => with(&stamp_header(DUMMY_MESSAGE), "[{\"message\":\"injected\"}]"),
            ],
        ),
        (
            "stamp that cannot be decoded",
            php_array![
                "body" => "{\"message\":\"hello\"}",
                "headers" => with(&stamp_header(SerializerStamp::CLASS), "[{}]"),
            ],
        ),
    ]
}

#[test]
fn testDecodingFailureKeepsTheStampsThatDecode() {
    LazyLock::force(&DUMMY);
    for (name, encoded) in envelopes_that_fail_to_decode_with_a_redelivery_stamp() {
        let envelope = serializer().decode(&encoded).unwrap();

        assert!(is_decoding_failure(&envelope), "{name}");
        assert_eq!(
            2,
            RedeliveryStamp::get_retry_count_from_envelope(&envelope),
            "{name}"
        );
    }
}

#[test]
fn testEncodingDecodeFailureWrapperReemitsOriginalPayload() {
    let serializer = serializer();

    let original = php_array![
        "body" => "{\"some\":\"payload\"}",
        "headers" => php_array!["type" => "App\\NonExistentMessage", "Content-Type" => "application/json"],
    ];

    let wrapper = serializer.decode(&original).unwrap();
    assert!(is_decoding_failure(&wrapper));

    let re_encoded = serializer
        .encode(&wrapper.with([stamp(RedeliveryStamp::new(1, None))]))
        .unwrap();

    assert_eq!(
        "{\"some\":\"payload\"}",
        body(&re_encoded),
        "Re-sending a decode-failure wrapper must re-emit the original payload."
    );
    assert_eq!(
        Some(Value::from("App\\NonExistentMessage")),
        header(&re_encoded, "type"),
        "The original type header must be preserved so a later decode can succeed after a fix."
    );
    assert!(
        header(&re_encoded, &stamp_header(RedeliveryStamp::CLASS)).is_some(),
        "Current stamps must be in the headers so the retry counter survives."
    );
}

/// `new MessageDecodingFailedException('Could not decode message', 0, null, $encodedEnvelope)`.
fn decoding_failure(encoded: PhpArray) -> Object {
    Arc::new(MessengerException::new(
        ExceptionClass::MessageDecodingFailed(encoded),
        "Could not decode message",
    ))
}

#[test]
fn testEncodingDecodeFailureWrapperWithoutOriginalHeaders() {
    let serializer = serializer();

    // PhpSerializer::encode() returns a body without any headers
    let envelope = envelope(decoding_failure(php_array!["body" => "a:0:{}"]), vec![]);

    let re_encoded = serializer.encode(&envelope).unwrap();

    assert_eq!("a:0:{}", body(&re_encoded));
    assert_eq!(
        Some(Value::from(
            "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException"
        )),
        header(&re_encoded, "type")
    );
    assert!(
        header(&re_encoded, "Content-Type").is_none(),
        "The content type must not describe a body encoded by another serializer."
    );
}

#[test]
fn testEncodingDecodeFailureWrapperWithoutOriginalBody() {
    let serializer = serializer();

    let envelope = envelope(
        decoding_failure(php_array!["headers" => php_array!["type" => "App\\NonExistentMessage"]]),
        vec![],
    );

    let re_encoded = serializer.encode(&envelope).unwrap();

    assert!(body(&re_encoded).contains("Could not decode message"));
    assert_eq!(
        Some(Value::from(
            "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException"
        )),
        header(&re_encoded, "type"),
        "Without an original body, the headers must describe the body that was actually encoded."
    );
    assert_eq!(
        Some(Value::from("application/json")),
        header(&re_encoded, "Content-Type")
    );
    let decoded = php2rs_compatibility_tools::value::json::decode_assoc(
        body(&re_encoded).as_bytes(),
        512,
        false,
    )
    .unwrap();
    let Value::Array(decoded) = decoded else {
        panic!("not an object: {decoded:?}");
    };
    assert!(
        !decoded.contains_key(&"trace".into()),
        "The stack trace holds the arguments of every call and must be left out."
    );
    assert!(decoded.contains_key(&"traceAsString".into()));
}

#[test]
fn testDecodingTheFailureOfAnEnvelopeWithoutTypeCarriesThatEnvelope() {
    let serializer = serializer();
    let mut encoded = serializer
        .encode(&envelope(dummy("Hello"), vec![]))
        .unwrap();
    let mut encoded_headers = headers(&encoded);
    encoded_headers.remove(&"type".into());
    encoded.insert("headers", Value::Array(encoded_headers));

    let re_encoded = serializer
        .encode(
            &serializer
                .decode(&encoded)
                .unwrap()
                .with([stamp(RedeliveryStamp::new(1, None))]),
        )
        .unwrap();
    let envelope = serializer.decode(&re_encoded).unwrap();
    let failure = failure(&envelope).unwrap();

    assert_eq!(
        "Encoded envelope does not have a \"type\" header.",
        failure.message().to_string_lossy()
    );
    let mut expected_headers = headers(&re_encoded);
    expected_headers.remove(&"type".into());
    let expected = php_array!["body" => body(&encoded), "headers" => expected_headers];
    assert!(
        Value::Array(expected)
            .identical(&Value::Array(failure.encoded_envelope().unwrap().clone()))
    );
    assert_eq!(1, RedeliveryStamp::get_retry_count_from_envelope(&envelope));
}

#[test]
fn testDecodingNeverDeserializesADecodingFailure() {
    let failure_body = php2rs_compatibility_tools::value::json::encode(
        &Value::Array(php_array![
            "message" => "Cannot decode.",
            "code" => 0,
            "previous" => Value::Null,
            "encodedEnvelope" => php_array![
                "body" => "{\"message\":\"Hello\"}",
                "headers" => php_array!["type" => DUMMY_MESSAGE],
            ],
        ]),
        0,
        512,
    )
    .unwrap()
    .json
    .unwrap();
    let encoded = php_array![
        "body" => failure_body.as_str(),
        "headers" => php_array![
            "type" => "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException",
            stamp_header(BusNameStamp::CLASS) => "[{\"busName\":\"other_bus\"}]",
        ],
    ];

    let envelope = serializer().decode(&encoded).unwrap();
    let failure = failure(&envelope).unwrap();

    assert_eq!(
        "Encoded envelope does not have a \"type\" header.",
        failure.message().to_string_lossy()
    );
    let mut expected_headers = headers(&encoded);
    expected_headers.remove(&"type".into());
    let expected = php_array!["body" => body(&encoded), "headers" => expected_headers];
    assert!(
        Value::Array(expected)
            .identical(&Value::Array(failure.encoded_envelope().unwrap().clone()))
    );
    assert_eq!(
        Some("other_bus".to_owned()),
        envelope
            .last_of::<BusNameStamp>(BusNameStamp::CLASS)
            .map(|s| s.get_bus_name().clone())
    );
}

#[test]
fn testDecodingFailsWithAStampHeaderThatDoesNotFitTheStamp() {
    LazyLock::force(&DUMMY);
    let envelope = serializer()
        .decode(&php_array![
            "body" => "{\"message\":\"hello\"}",
            "headers" => php_array![
                "type" => DUMMY_MESSAGE,
                stamp_header(ValidationStamp::CLASS) => "[{\"groups\":\"foo\"}]",
            ],
        ])
        .unwrap();

    assert!(is_decoding_failure(&envelope));
}

#[test]
fn testDecodingFailsWithABodyThatDoesNotFitTheMessage() {
    LazyLock::force(&DUMMY);
    let envelope = serializer()
        .decode(&type_only("{\"message\":[\"hello\"]}", DUMMY_MESSAGE))
        .unwrap();

    assert!(is_decoding_failure(&envelope));
}

#[test]
fn testDecodingFailsWithAStampHeaderThatIsNotAStamp() {
    LazyLock::force(&DUMMY);
    let envelope = serializer()
        .decode(&php_array![
            "body" => "{\"message\":\"hello\"}",
            "headers" => php_array![
                "type" => DUMMY_MESSAGE,
                stamp_header(DUMMY_MESSAGE) => "[{\"message\":\"injected\"}]",
            ],
        ])
        .unwrap();

    let failure = failure(&envelope).unwrap();
    assert_eq!(
        format!("Could not decode stamp: \"{DUMMY_MESSAGE}\" is not a \"{STAMP_INTERFACE}\"."),
        failure.message().to_string_lossy()
    );
}

#[test]
fn testDecodedSkipsNonSendableStamps() {
    LazyLock::force(&DUMMY);
    let envelope = serializer()
        .decode(&php_array![
            "body" => "{\"message\":\"hello\"}",
            "headers" => php_array![
                "type" => DUMMY_MESSAGE,
                stamp_header(ReceivedStamp::CLASS) => "[{\"transportName\":\"injected\"}]",
                stamp_header(BusNameStamp::CLASS) => "[{\"busName\":\"the_bus\"}]",
            ],
        ])
        .unwrap();

    assert!(envelope.last(ReceivedStamp::CLASS).is_none());
    assert_stamps_equal(
        &[stamp(BusNameStamp::new("the_bus"))],
        envelope.all_of(BusNameStamp::CLASS),
    );
}

#[test]
fn testDecodedSerializerStampSkipsCodeAffectingContextOptions() {
    LazyLock::force(&DUMMY);
    let callback = format!("{TESTS}DummySymfonySerializerCallback");
    let shout = php_array![callback.as_str(), "shout"];
    let context = php_array![
        "callbacks" => php_array!["message" => shout.clone()],
        "circular_reference_handler" => shout.clone(),
        "max_depth_handler" => shout,
        "load_options" => 2, // \LIBXML_NOENT
        "datetime_format" => "Y-m-d",
    ];
    let header = php2rs_compatibility_tools::value::json::encode(
        &Value::Array(PhpArray::list([Value::Array(
            php_array!["context" => context],
        )])),
        0,
        512,
    )
    .unwrap()
    .json
    .unwrap();

    let envelope = serializer()
        .decode(&php_array![
            "body" => "{\"message\":\"hello\"}",
            "headers" => php_array![
                "type" => DUMMY_MESSAGE,
                stamp_header(SerializerStamp::CLASS) => header.as_str(),
            ],
        ])
        .unwrap();

    assert!(message_of(&envelope).identical(&Value::from("hello")));
    let stamp = envelope
        .last_of::<SerializerStamp>(SerializerStamp::CLASS)
        .unwrap();
    assert!(
        Value::Array(stamp.get_context().clone())
            .identical(&Value::Array(php_array!["datetime_format" => "Y-m-d"]))
    );
}

/// The stamp declarations match PHP's reflection
/// (`oracle/recorders/messenger_serializer_classes.php`).
#[test]
fn stamp_declarations_match_php_reflection() {
    use php2rs_compatibility_tools::value::reflection::ParameterKind;
    use php2rs_rustfony_messenger::transport::serialization::stamp_models;

    let recorded: serde_json::Value =
        serde_json::from_str(include_str!("data/serializer_classes.json")).unwrap();
    let models = stamp_models::sendable_models();
    let recorded = recorded.as_array().unwrap();
    assert_eq!(recorded.len(), models.len());
    for (php, model) in recorded.iter().zip(&models) {
        let info = model.info();
        assert_eq!(php["class"], info.name.as_str());
        let interfaces: Vec<&str> = info.interfaces.iter().map(String::as_str).collect();
        let php_interfaces: Vec<&str> = php["interfaces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i.as_str().unwrap())
            .collect();
        assert_eq!(php_interfaces, interfaces, "{}", info.name);
        let properties: Vec<serde_json::Value> = info
            .properties
            .iter()
            .map(|p| {
                serde_json::json!({
                    "name": p.name,
                    "visibility": p.visibility.as_str(),
                    "type": p.ty.as_ref().map_or_default(ToString::to_string),
                    "promoted": model.promoted_properties().contains(&p.name),
                })
            })
            .collect();
        assert_eq!(
            php["properties"],
            serde_json::Value::from(properties),
            "{}",
            info.name
        );
        let constructor: Vec<serde_json::Value> = info
            .constructor()
            .map_or_default(|c| c.parameters.clone())
            .iter()
            .map(|p| {
                serde_json::json!({
                    "name": p.name,
                    "type": p.ty.as_ref().map_or_default(ToString::to_string),
                    "optional": p.kind == ParameterKind::Optional,
                })
            })
            .collect();
        assert_eq!(
            php["constructor"],
            serde_json::Value::from(constructor),
            "{}",
            info.name
        );
        let getters: Vec<serde_json::Value> = info
            .methods
            .iter()
            .filter(|m| {
                m.name != "__construct"
                    && m.is_public()
                    && !m.is_static()
                    && m.number_of_required_parameters() == 0
            })
            .map(|m| {
                serde_json::json!({
                    "name": m.name,
                    "returns": m.return_type.as_ref().map_or_default(ToString::to_string),
                })
            })
            .collect();
        assert_eq!(
            php["getters"],
            serde_json::Value::from(getters),
            "{}",
            info.name
        );
    }
}
