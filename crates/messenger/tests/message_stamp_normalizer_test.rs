//! Upstream: symfony/messenger Tests/Transport/Serialization/Normalizer/MessageStampNormalizerTest.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_messenger::stamp::{
    ChainStamp, DelayStamp, DispatchOnFailureStamp, FailedMessageStamp, HandlerArgumentsStamp,
    Stamp, StampInterface,
};
use php2rs_rustfony_messenger::transport::serialization::MESSENGER_SERIALIZATION_CONTEXT;
use php2rs_rustfony_messenger::transport::serialization::normalizer::MessageStampNormalizer;
use rstest::rstest;
use symfony_serializer::exception::Class;
use symfony_serializer::normalizer::{
    ArrayDenormalizer, DenormalizerInterface as _, NormalizerInterface as _, ObjectNormalizer,
    ObjectNormalizerArgs,
};
use symfony_serializer::{Component, Context, Serializer as SymfonySerializer};

use crate::serializer_test::{DUMMY, SECOND, dummy, object};
use crate::support::{DUMMY_MESSAGE, SECOND_MESSAGE, enveloped};

/// `setUp()`: the normalizer, linked to its serializer.
struct Fixture {
    normalizer: Arc<MessageStampNormalizer>,
    _serializer: Arc<SymfonySerializer>,
}

fn set_up() -> Fixture {
    LazyLock::force(&DUMMY);
    LazyLock::force(&SECOND);
    let normalizer = Arc::new(MessageStampNormalizer::new());
    let normalizers: Vec<Component> = vec![
        Arc::clone(&normalizer) as Component,
        Arc::new(ArrayDenormalizer::new()),
        Arc::new(ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap()),
    ];
    let serializer = SymfonySerializer::new(normalizers, vec![], PhpArray::new()).unwrap();
    Fixture {
        normalizer,
        _serializer: serializer,
    }
}

fn context() -> Context {
    php_array![MESSENGER_SERIALIZATION_CONTEXT => true]
}

fn second() -> Object {
    object(&SECOND, &[])
}

fn value(stamp: impl StampInterface) -> Value {
    Value::Object(Arc::new(stamp))
}

fn chain(messages: impl IntoIterator<Item = Object>) -> Value {
    value(ChainStamp::new(messages).unwrap())
}

fn class_of(value: &Value) -> &str {
    value.as_object().unwrap().class()
}

#[rstest]
#[case::chain(chain([second()]))]
#[case::dispatch_on_failure(value(DispatchOnFailureStamp::new(second())))]
#[case::failed_message(value(FailedMessageStamp::new(second())))]
fn testSupportsTheMessageStampsOfMessengerOnly(#[case] stamp: Value) {
    let normalizer = set_up().normalizer;
    let supports = |context: &Context| {
        let data = Value::Array(PhpArray::new());
        let class = class_of(&stamp);
        (
            normalizer
                .supports_normalization(&stamp, Some("json"), context)
                .unwrap(),
            normalizer
                .supports_denormalization(&data, class, Some("json"), context)
                .unwrap(),
        )
    };

    assert_eq!((true, true), supports(&context()));
    assert_eq!((false, false), supports(&PhpArray::new()));
}

#[test]
fn testOtherDataIsNotSupported() {
    let normalizer = set_up().normalizer;
    let data = Value::Array(PhpArray::new());

    for other in [Value::Object(second()), value(DelayStamp::new(1000))] {
        assert!(
            !normalizer
                .supports_normalization(&other, Some("json"), &context())
                .unwrap()
        );
        assert!(
            !normalizer
                .supports_denormalization(&data, class_of(&other), Some("json"), &context())
                .unwrap()
        );
    }
}

/// `[new DelayStamp(1000), new HandlerArgumentsStamp(['local'])]`.
fn stamps() -> Vec<Stamp> {
    vec![
        Arc::new(DelayStamp::new(1000)),
        Arc::new(HandlerArgumentsStamp::new(php_array!["local"])),
    ]
}

/// The normalized message, with the normalized `DelayStamp`.
fn normalized(message: &str) -> PhpArray {
    php_array![
        "type" => DUMMY_MESSAGE,
        "message" => php_array!["message" => message],
        "stamps" => php_array![
            php_array!["type" => DelayStamp::CLASS, "stamp" => php_array!["delay" => 1000]],
        ],
    ]
}

fn normalize(stamp: &Value) -> Value {
    let fixture = set_up();
    fixture
        .normalizer
        .normalize(stamp, Some("json"), &context())
        .unwrap()
}

/// The stamp of a class, made from its property, without its constructor.
fn property(class: &str, name: &str, value: Value) -> PhpArray {
    let mut properties = PhpArray::new();
    properties.insert(format!("\0{class}\0{name}"), value);
    properties
}

#[test]
fn testEachMessageIsNormalizedWithItsClassAndTheSendableStampsOfItsEnvelope() {
    let messages = php_array![
        Value::Object(second()),
        Value::Object(enveloped(dummy("third"), stamps())),
    ];
    let properties = property(ChainStamp::CLASS, "messages", Value::Array(messages));
    let stamp = ChainStamp::from_properties(&properties).unwrap();

    assert_eq!(
        Value::Array(php_array!["messages" => php_array![
            php_array![
                "type" => SECOND_MESSAGE,
                "message" => PhpArray::new(),
                "stamps" => PhpArray::new(),
            ],
            normalized("third"),
        ]]),
        normalize(&value(stamp))
    );
}

#[test]
fn testTheFailureMessageIsNormalizedWithItsClassAndTheSendableStampsOfItsEnvelope() {
    let message = Value::Object(enveloped(dummy("failure"), stamps()));
    let properties = property(DispatchOnFailureStamp::CLASS, "message", message);
    let stamp = DispatchOnFailureStamp::from_properties(&properties).unwrap();

    assert_eq!(
        Value::Array(normalized("failure")),
        normalize(&value(stamp))
    );
}

#[test]
fn testTheFailedMessageIsNormalizedWithItsClass() {
    assert_eq!(
        Value::Array(php_array![
            "type" => DUMMY_MESSAGE,
            "message" => php_array!["message" => "failed"],
            "stamps" => PhpArray::new(),
        ]),
        normalize(&value(FailedMessageStamp::new(dummy("failed"))))
    );
}

fn delay() -> Vec<Stamp> {
    vec![Arc::new(DelayStamp::new(1000))]
}

#[rstest]
#[case::chain(chain([second(), enveloped(dummy("third"), delay())]))]
#[case::dispatch_on_failure(value(DispatchOnFailureStamp::new(dummy("failure"))))]
#[case::dispatch_on_failure_with_an_envelope(value(DispatchOnFailureStamp::new(enveloped(
    dummy("failure"),
    delay()
))))]
#[case::failed_message(value(FailedMessageStamp::new(dummy("failed"))))]
fn testDenormalizingRestoresTheStamp(#[case] stamp: Value) {
    let fixture = set_up();
    let data = normalize(&stamp);

    let actual = fixture
        .normalizer
        .denormalize(data, class_of(&stamp), Some("json"), &context())
        .unwrap();

    assert!(
        php2rs_compatibility_tools::value::compare::loose_equals(&stamp, &actual),
        "{stamp:?} != {actual:?}"
    );
}

#[rstest]
#[case::chain_without_messages(
    ChainStamp::CLASS,
    php_array!["messages" => php_array![php_array!["message" => php_array![]]]]
)]
#[case::chain_with_a_message_type_that_is_not_a_class(
    ChainStamp::CLASS,
    php_array!["messages" => php_array![
        php_array!["type" => "NotAClass", "message" => php_array![]],
    ]]
)]
#[case::failure_message_without_type(
    DispatchOnFailureStamp::CLASS,
    php_array!["message" => php_array![]]
)]
#[case::failure_message_type_that_is_not_a_class(
    DispatchOnFailureStamp::CLASS,
    php_array!["type" => "NotAClass", "message" => php_array![]]
)]
#[case::failure_message_with_invalid_stamps(
    DispatchOnFailureStamp::CLASS,
    php_array![
        "type" => DUMMY_MESSAGE,
        "message" => php_array!["message" => "failure"],
        "stamps" => php_array![php_array!["stamp" => php_array![]]],
    ]
)]
#[case::failed_message_without_message(
    FailedMessageStamp::CLASS,
    php_array!["type" => DUMMY_MESSAGE]
)]
#[case::failed_message_that_is_not_an_array(FailedMessageStamp::CLASS, "failed")]
fn testDenormalizingFailsWithInvalidData(#[case] r#type: &str, #[case] data: impl Into<Value>) {
    let fixture = set_up();

    let error = fixture
        .normalizer
        .denormalize(data.into(), r#type, Some("json"), &context())
        .unwrap_err();

    assert!(
        matches!(error.class, Class::NotNormalizableValue(_)),
        "{error:?}"
    );
    assert_eq!(
        format!("The data is not a valid \"{type}\" representation."),
        error.message
    );
}
