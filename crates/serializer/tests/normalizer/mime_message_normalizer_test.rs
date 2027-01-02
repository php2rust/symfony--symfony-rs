//! MimeMessageNormalizerTest.php at symfony/serializer: the messages and
//! parts are values of the Rust Mime component, given to the serializer
//! as PHP objects (`php2rs_rustfony_serializer::mime`).
//!
//! Upstream: symfony/serializer Tests/Normalizer/MimeMessageNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::encoder::JsonEncoder;
use php2rs_rustfony_serializer::mime::{self, ABSTRACT_PART};
use php2rs_rustfony_serializer::normalizer::array_denormalizer::ArrayDenormalizer;
use php2rs_rustfony_serializer::normalizer::date_time_normalizer::DateTimeNormalizer;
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
use symfony_mime::header::{DateHeader, Header, Headers, ParameterizedHeader, UnstructuredHeader};
use symfony_mime::part::{Body, DataPart, File, MultipartPart, Part, TextPart};
use symfony_mime::raw_message::RawMessage;
use symfony_mime::{AnyMessage, Email, Message};
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpStanExtractor, ReflectionExtractor};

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
    let extractor = Arc::new(PropertyInfoExtractor::new(
        vec![],
        vec![
            Arc::new(PhpStanExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        vec![],
        vec![],
        vec![],
    ));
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
            Arc::new(DateTimeNormalizer::default()),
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
    let part = |part: Part| mime::part_to_value(&part).unwrap();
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
        "dates" => {
            let mut headers = Headers::default();
            headers.add_date_header("Date", date()).unwrap();
            headers.add_date_header("Expires", date()).unwrap();
            headers
                .add(UnstructuredHeader::new("In-Reply-To", "<original@example.com>").unwrap())
                .unwrap();
            headers
                .add_id_header("References", ["original@example.com", "reply@example.com"])
                .unwrap();
            mime::headers_to_value(&headers).unwrap()
        }
        "binary_part" => part(pdf().into()),
        "mixed_part" => part(mixed_part()),
        "related_part" => {
            let mut logo = logo();
            logo.get_headers_mut()
                .add_id_header("Content-ID", ["logo@example.com"])
                .unwrap();
            part(related_part(logo))
        }
        "email_in_another_charset" => message(AnyMessage::from(latin_1_email())),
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
#[case::dates("dates")]
#[case::binary_part("binary_part")]
#[case::mixed_part("mixed_part")]
#[case::related_part("related_part")]
#[case::email_in_another_charset("email_in_another_charset")]
fn serialized_like_php(serializer: Arc<Serializer>, #[case] case: &str) {
    let json = serializer
        .serialize(&recorded_value(case), "json", &PhpArray::new())
        .unwrap();
    assert_eq!(recorded(case), String::from_utf8_lossy(json.as_bytes()));
}

/// The same for a part of a file: an empty file named as the recorded one.
#[rstest]
fn a_file_part_is_serialized_like_php(serializer: Arc<Serializer>) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("source.php");
    std::fs::write(&path, "").unwrap();
    let path = path.to_str().unwrap();
    let part = data_part(File::new(path, None), "source.txt", "text/plain");

    let json = serializer
        .serialize(
            &mime::part_to_value(&part.into()).unwrap(),
            "json",
            &PhpArray::new(),
        )
        .unwrap();

    let mut expected: Json = serde_json::from_str(&recorded("file_part")).unwrap();
    expected["body"]["path"] = path.into();
    assert_eq!(
        expected,
        serde_json::from_slice::<Json>(json.as_bytes()).unwrap()
    );
}

/// `new \DateTimeImmutable('2026-01-02 03:04:05 +02:00')`.
fn date() -> DateTimeImmutable {
    DateTimeImmutable::new("2026-01-02 03:04:05 +02:00", None).unwrap()
}

/// `new DataPart($body, $filename, $contentType)`.
fn data_part(body: impl Into<Body>, filename: &str, content_type: &str) -> DataPart {
    DataPart::new(body, Some(filename.as_bytes()), Some(content_type), None).unwrap()
}

fn csv() -> DataPart {
    data_part("a;b", "report.csv", "text/csv")
}

fn pdf() -> DataPart {
    data_part(
        b"%PDF-1.7\n%\xE2\xE3\xCF\xD3".to_vec(),
        "invoice.pdf",
        "application/pdf",
    )
}

fn logo() -> DataPart {
    let mut logo = data_part("GIF89a", "logo.gif", "image/gif");
    logo.set_content_id("logo@example.com").unwrap();
    logo
}

fn html_part(html: &str) -> Part {
    TextPart::new(html, Some("utf-8"), "html", None)
        .unwrap()
        .into()
}

fn mixed_part() -> Part {
    MultipartPart::mixed([
        MultipartPart::alternative([
            TextPart::plain("Text").unwrap().into(),
            html_part("<p>HTML</p>"),
        ])
        .into(),
        csv().into(),
    ])
    .into()
}

fn related_part(logo: DataPart) -> Part {
    MultipartPart::related(
        html_part("<img src=\"cid:logo@example.com\">"),
        logo.into(),
        [],
    )
    .unwrap()
    .into()
}

/// The email with a text and an HTML text in ISO-8859-1.
fn latin_1_email() -> Email {
    let mut email = Email::default();
    email
        .text(Some(b"caf\xE9".to_vec().into()), "iso-8859-1")
        .unwrap();
    email
        .html(Some(b"<p>caf\xE9</p>".to_vec().into()), "iso-8859-1")
        .unwrap();
    email
}

/// `$serializer->deserialize($serializer->serialize($email, 'json'),
/// Email::class, 'json')`, with the email as a PHP object.
fn round_trip(serializer: &Serializer, email: Email) -> (Value, Value) {
    let email = mime::message_to_value(&AnyMessage::from(email)).unwrap();
    let json = serializer
        .serialize(&email, "json", &PhpArray::new())
        .unwrap();
    let denormalized = serializer
        .deserialize(&Value::String(json), Email::CLASS, "json", &PhpArray::new())
        .unwrap();
    (email, denormalized)
}

/// `(new Email())->text('Text content')`.
fn text_email() -> Email {
    let mut email = Email::default();
    email.text(Some("Text content".into()), "utf-8").unwrap();
    email
}

#[rstest]
#[case::date(DateHeader::new("Date", date()).unwrap().into())]
#[case::in_reply_to(
    UnstructuredHeader::new("In-Reply-To", "<original@example.com>").unwrap().into()
)]
#[case::references(
    UnstructuredHeader::new("References", "<original@example.com> <reply@example.com>")
        .unwrap()
        .into()
)]
#[case::expires(DateHeader::new("Expires", date()).unwrap().into())]
#[case::parameterized(
    ParameterizedHeader::new("X-Campaign", "welcome", [("variant", Some("b"))]).unwrap().into()
)]
fn testHeadersRoundTrip(serializer: Arc<Serializer>, #[case] header: Header) {
    let mut email = text_email();
    email.get_headers_mut().add(header).unwrap();

    let (email, denormalized) = round_trip(&serializer, email);

    declared::assert_equals(
        call(&email, "getHeaders"),
        &call(&denormalized, "getHeaders"),
    );
}

#[rstest]
#[case::media_type(csv())]
#[case::binary_content(pdf())]
#[case::content_id({
    let mut logo = logo();
    logo.as_inline();
    logo
})]
#[case::file_with_another_media_type(data_part(
    File::new(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"), None),
    "source.txt",
    "text/plain",
))]
fn testAttachmentsRoundTrip(serializer: Arc<Serializer>, #[case] attachment: DataPart) {
    let mut email = text_email();
    email.add_part(attachment);

    let (email, denormalized) = round_trip(&serializer, email);

    declared::assert_equals(
        call(&email, "getAttachments"),
        &call(&denormalized, "getAttachments"),
    );
}

#[rstest]
fn testDenormalizeAttachmentWithoutClass(serializer: Arc<Serializer>) {
    let data = php_array!["attachments" => php_array![
        php_array!["body" => "a;b", "filename" => "report.csv", "contentType" => "text/csv"],
    ]];

    let email = denormalize(&serializer, data.into(), Email::CLASS).unwrap();

    declared::assert_equals(
        php_array![mime::part_to_value(&csv().into()).unwrap()],
        &call(&email, "getAttachments"),
    );
}

#[rstest]
#[case::text(TextPart::plain("Text content").unwrap().into())]
#[case::text_in_another_charset(
    TextPart::new(b"caf\xE9".to_vec(), Some("iso-8859-1"), "plain", None).unwrap().into()
)]
#[case::mixed(mixed_part())]
#[case::related(related_part(logo()))]
fn testBodyRoundTrip(serializer: Arc<Serializer>, #[case] body: Part) {
    let mut email = Email::default();
    email.set_body(Some(body));

    let (email, denormalized) = round_trip(&serializer, email);

    declared::assert_equals(call(&email, "getBody"), &call(&denormalized, "getBody"));
}

#[rstest]
fn testTextInAnotherCharsetRoundTrip(serializer: Arc<Serializer>) {
    let (email, denormalized) = round_trip(&serializer, latin_1_email());

    declared::assert_equals(email, &denormalized);
}
