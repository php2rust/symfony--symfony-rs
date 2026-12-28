//! MimeMessageNormalizerTest.php at symfony/serializer: the messages and
//! parts are values of the Rust Mime component, given to the serializer
//! as PHP objects (`php2rs_rustfony_serializer::mime`).
//!
//! Upstream: symfony/serializer Tests/Normalizer/MimeMessageNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::encoder::JsonEncoder;
use php2rs_rustfony_serializer::mime::{self, ABSTRACT_PART};
use php2rs_rustfony_serializer::normalizer::array_denormalizer::ArrayDenormalizer;
use php2rs_rustfony_serializer::normalizer::mime_message_normalizer::MimeMessageNormalizer;
use php2rs_rustfony_serializer::normalizer::object_normalizer::ObjectNormalizerArgs;
use php2rs_rustfony_serializer::normalizer::property_normalizer::{
    PropertyNormalizer, PropertyNormalizerArgs,
};
use php2rs_rustfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, ObjectNormalizer,
};
use php2rs_rustfony_serializer::{Component, Error, Serializer, SerializerInterface};
use rstest::{fixture, rstest};
use serde_json::Value as Json;
use symfony_mime::address::Address;
use symfony_mime::header::Headers;
use symfony_mime::part::{DataPart, Part, TextPart};
use symfony_mime::raw_message::RawMessage;
use symfony_mime::{AnyMessage, Email, Message};
use symfony_property_info::extractor::PhpDocExtractor;

use crate::declared;

const NOT_NORMALIZABLE: &str =
    "Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException";

/// `MimeMessageNormalizerTestForeignClass`.
fn foreign_class() -> String {
    declared::class("Normalizer\\MimeMessageNormalizerTestForeignClass")
}

/// `createMimeSerializer()`.
#[fixture]
fn serializer() -> Arc<Serializer> {
    declared::declare();
    mime::declare();
    let extractor = Arc::new(PhpDocExtractor::default());
    let property_normalizer: Component = Arc::new(
        PropertyNormalizer::new(PropertyNormalizerArgs {
            property_type_extractor: Some(extractor.clone()),
            ..PropertyNormalizerArgs::default()
        })
        .unwrap(),
    );
    Serializer::new(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            Arc::new(MimeMessageNormalizer::new(property_normalizer.clone()).unwrap()),
            Arc::new(
                ObjectNormalizer::new(ObjectNormalizerArgs {
                    property_type_extractor: Some(extractor),
                    ..ObjectNormalizerArgs::default()
                })
                .unwrap(),
            ),
            property_normalizer,
        ],
        vec![Arc::new(JsonEncoder::default())],
        PhpArray::new(),
    )
    .unwrap()
}

fn normalize(serializer: &Serializer, data: &Value) -> Value {
    serializer.normalize(data, None, &PhpArray::new()).unwrap()
}

fn denormalize(serializer: &Serializer, data: Value, ty: &str) -> Result<Value, Error> {
    serializer.denormalize(data, ty, None, &PhpArray::new())
}

fn key<'a>(array: &'a Value, name: &str) -> &'a Value {
    array.as_array().unwrap().get(&Key::from(name)).unwrap()
}

fn call(object: &Value, method: &str) -> Value {
    object
        .as_object()
        .unwrap()
        .call_method(method, &[])
        .unwrap()
        .unwrap()
}

fn assert_not_normalizable(result: Result<Value, Error>, message: &str) {
    let error = result.unwrap_err();
    assert!(error.is_a(NOT_NORMALIZABLE), "{}", error.class_name());
    assert_eq!(message, error.get_message());
}

/// `new TextPart('Text content')` with the header `foo: bar`.
fn text_part() -> Part {
    let mut part = TextPart::plain("Text content").unwrap();
    part.get_headers_mut().add_header("foo", "bar").unwrap();
    Part::Text(part)
}

/// `(new Email())->subject('Text subject')->text('Text content')`.
fn email() -> Email {
    let mut email = Email::default();
    email.subject("Text subject").unwrap();
    email.text(Some("Text content".into()), "utf-8").unwrap();
    email
}

#[rstest]
fn testDenormalizePartRoundTrip(serializer: Arc<Serializer>) {
    let part = mime::part_to_value(&text_part()).unwrap();

    let normalized = normalize(&serializer, &part);
    assert_eq!(&Value::from(TextPart::CLASS), key(&normalized, "class"));

    declared::assert_equals(
        part,
        &denormalize(&serializer, normalized, ABSTRACT_PART).unwrap(),
    );
}

#[rstest]
fn testDenormalizeRejectsForeignClassInPart(serializer: Arc<Serializer>) {
    assert_not_normalizable(
        denormalize(
            &serializer,
            Value::Array(php_array![
                "class" => foreign_class(),
                "marker" => "foo",
                "headers" => PhpArray::new(),
            ]),
            ABSTRACT_PART,
        ),
        "Expected a subclass of \"Symfony\\Component\\Mime\\Part\\AbstractPart\", got \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\MimeMessageNormalizerTestForeignClass\".",
    );
}

#[rstest]
fn testDenormalizeRejectsNonStringClassInPart(serializer: Arc<Serializer>) {
    assert_not_normalizable(
        denormalize(
            &serializer,
            Value::Array(php_array![
                "class" => PhpArray::new(),
                "headers" => PhpArray::new(),
            ]),
            ABSTRACT_PART,
        ),
        "Expected a subclass of \"Symfony\\Component\\Mime\\Part\\AbstractPart\", got \"array\".",
    );
}

#[rstest]
fn testNormalizeAddsTheMessageClass(serializer: Arc<Serializer>) {
    let email = mime::message_to_value(&AnyMessage::from(Email::default())).unwrap();
    assert_eq!(
        &Value::from(Email::CLASS),
        key(&normalize(&serializer, &email), "class")
    );
    let raw = mime::message_to_value(&AnyMessage::from(RawMessage::new("Raw content"))).unwrap();
    assert_eq!(
        &Value::from(RawMessage::CLASS),
        key(&normalize(&serializer, &raw), "class")
    );
}

#[rstest]
fn testDenormalizeMessageFromRawMessageType(serializer: Arc<Serializer>) {
    // no addresses: egulias/email-validator is not installed on low-deps
    let email = email();
    let value = mime::message_to_value(&AnyMessage::from(email.clone())).unwrap();

    let denormalized = denormalize(
        &serializer,
        normalize(&serializer, &value),
        RawMessage::CLASS,
    )
    .unwrap();

    assert!(denormalized.as_object().unwrap().instance_of(Email::CLASS));
    assert_eq!(
        Value::from("Text content"),
        call(&denormalized, "getTextBody")
    );
    declared::assert_equals(
        mime::headers_to_value(email.get_headers()).unwrap(),
        &call(&denormalized, "getHeaders"),
    );
}

#[rstest]
fn testDenormalizeRawMessageFromRawMessageType(serializer: Arc<Serializer>) {
    let raw = mime::message_to_value(&AnyMessage::from(RawMessage::new("Raw content"))).unwrap();

    let denormalized =
        denormalize(&serializer, normalize(&serializer, &raw), RawMessage::CLASS).unwrap();

    assert_eq!(RawMessage::CLASS, denormalized.as_object().unwrap().class());
    assert_eq!(Value::from("Raw content"), call(&denormalized, "toString"));
}

#[rstest]
fn testDenormalizeRejectsForeignClassInMessage(serializer: Arc<Serializer>) {
    assert_not_normalizable(
        denormalize(
            &serializer,
            Value::Array(php_array!["class" => foreign_class(), "marker" => "foo"]),
            RawMessage::CLASS,
        ),
        "Expected a subclass of \"Symfony\\Component\\Mime\\RawMessage\", got \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\MimeMessageNormalizerTestForeignClass\".",
    );
}

#[rstest]
fn testDenormalizeRejectsNonArrayDataInPart(serializer: Arc<Serializer>) {
    assert_not_normalizable(
        denormalize(&serializer, Value::from("a string"), ABSTRACT_PART),
        "Expected a subclass of \"Symfony\\Component\\Mime\\Part\\AbstractPart\", got \"null\".",
    );
}

#[rstest]
fn testDenormalizeNonArrayDataAsMessage(serializer: Arc<Serializer>) {
    let message = denormalize(&serializer, Value::from("a string"), RawMessage::CLASS).unwrap();
    assert_eq!(RawMessage::CLASS, message.as_object().unwrap().class());
    assert_eq!(Value::from("a string"), call(&message, "toString"));
    assert!(
        denormalize(&serializer, Value::from("a string"), Email::CLASS)
            .unwrap()
            .as_object()
            .unwrap()
            .instance_of(Email::CLASS)
    );
}

/// The PHP objects give back the Rust values they were made from, also
/// after a trip through the serializer.
#[rstest]
fn rust_values_survive_the_serializer(serializer: Arc<Serializer>) {
    let part = text_part();
    let value = mime::part_to_value(&part).unwrap();
    let back = denormalize(&serializer, normalize(&serializer, &value), ABSTRACT_PART).unwrap();
    assert_eq!(part, mime::part_from_value(&back).unwrap());

    let email = email();
    let value = mime::message_to_value(&AnyMessage::from(email.clone())).unwrap();
    let back = denormalize(&serializer, normalize(&serializer, &value), Email::CLASS).unwrap();
    let AnyMessage::Email(back) = mime::message_from_value(&back).unwrap() else {
        panic!("an Email")
    };
    assert_eq!(email, *back);
}

/// `tests/data/mime.json` (`scripts/record.sh serializer-mime`): the JSON
/// PHP's serializer gives for each case.
fn recorded(case: &str) -> String {
    let data: Json = serde_json::from_str(include_str!("../data/mime.json")).expect("mime.json");
    data[case].as_str().expect("a recorded case").to_owned()
}

/// The values the recorder serializes, made with the Rust component.
fn recorded_value(case: &str) -> Value {
    let message = |message: AnyMessage| mime::message_to_value(&message).unwrap();
    match case {
        "text_part" => mime::part_to_value(&text_part()).unwrap(),
        "data_part" => {
            let mut part = DataPart::new(
                "data",
                Some(b"file.txt".as_slice()),
                Some("text/plain"),
                None,
            )
            .unwrap();
            part.set_content_id("cid@example.com").unwrap();
            mime::part_to_value(&Part::Data(part)).unwrap()
        }
        "headers" => {
            let mut headers = Headers::default();
            headers.add_text_header("Subject", "Hello").unwrap();
            headers
                .add_parameterized_header(
                    "Content-Disposition",
                    "attachment",
                    [("filename", Some("a.txt"))],
                )
                .unwrap();
            headers
                .add_mailbox_list_header(
                    "From",
                    vec![
                        Address::new("a@example.com", "A").unwrap(),
                        Address::new("b@example.com", "").unwrap(),
                    ],
                )
                .unwrap();
            headers
                .add_mailbox_header("Sender", Address::new("s@example.com", "").unwrap())
                .unwrap();
            headers
                .add_path_header("Return-Path", Address::new("r@example.com", "").unwrap())
                .unwrap();
            headers
                .add_id_header("Message-ID", ["id@example.com"])
                .unwrap();
            headers.set_max_line_length(60);
            mime::headers_to_value(&headers).unwrap()
        }
        "raw_message" => message(AnyMessage::from(RawMessage::new("Raw content"))),
        "raw_chunks" => message(AnyMessage::from(RawMessage::from_chunks(["a", "b"]))),
        "message" => message(AnyMessage::from(Message::new(
            None,
            Some(Part::Text(TextPart::plain("body").unwrap())),
        ))),
        _ => {
            let mut email = email();
            email.html(Some("<b>Hi</b>".into()), "iso-8859-1").unwrap();
            email.add_part(
                DataPart::new("attached", Some(b"a.txt".as_slice()), None, None).unwrap(),
            );
            message(AnyMessage::from(email))
        }
    }
}

/// The serializer of the test gives PHP's JSON for the Rust values.
#[rstest]
#[case::text_part("text_part")]
#[case::data_part("data_part")]
#[case::headers("headers")]
#[case::raw_message("raw_message")]
#[case::raw_chunks("raw_chunks")]
#[case::message("message")]
#[case::email("email")]
fn serialized_like_php(serializer: Arc<Serializer>, #[case] case: &str) {
    let json = serializer
        .serialize(&recorded_value(case), "json", &PhpArray::new())
        .unwrap();
    assert_eq!(recorded(case), String::from_utf8_lossy(json.as_bytes()));
}
