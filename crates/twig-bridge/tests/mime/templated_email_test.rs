//! Port of Symfony\Bridge\Twig\Tests\Mime\TemplatedEmailTest.php.
//!
//! testSymfonySerialize's expected JSON is upstream's heredoc
//! (`tests/fixtures/templated_email/symfony_serialize.txt`). The test
//! file's
//! `TemplatedEmailToStringGadget` is [`Gadget`], declared to
//! `unserialize()` as the test file declares it to PHP.
//!
//! Upstream: symfony/twig-bridge Tests/Mime/TemplatedEmailTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::json::{
    JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, decode_object, encode,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value, php_array};
use symfony_mime::part::DataPart;
use symfony_mime::serialization::{
    serialize_message, serialize_message_data, serialize_payload, unserialize_message,
    unserialize_message_with,
};
use symfony_mime::{AnyMessage, Class};
use symfony_property_info::extractor::PhpDocExtractor;
use symfony_serializer::encoder::JsonEncoder;
use symfony_serializer::normalizer::ObjectNormalizer;
use symfony_serializer::normalizer::array_denormalizer::ArrayDenormalizer;
use symfony_serializer::normalizer::mime_message_normalizer::MimeMessageNormalizer;
use symfony_serializer::normalizer::object_normalizer::ObjectNormalizerArgs;
use symfony_serializer::normalizer::property_normalizer::{
    PropertyNormalizer, PropertyNormalizerArgs,
};
use symfony_serializer::{Component, Serializer, SerializerInterface, mime};
use symfony_twig_bridge::mime::{TemplatedEmail, TemplatedEmailExt};
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;

#[test]
fn test() {
    let mut email = TemplatedEmail::create(None, None);
    let context = php_array!["product" => Value::from("Symfony")];
    email.context(context.clone()).unwrap();
    assert_eq!(context, email.get_context().unwrap());

    let template = "text";
    email.text_template(Some(template)).unwrap();
    assert_eq!(
        Some(template.to_owned()),
        email.get_text_template().unwrap()
    );

    let template = "html";
    email.html_template(Some(template)).unwrap();
    assert_eq!(
        Some(template.to_owned()),
        email.get_html_template().unwrap()
    );
}

#[test]
fn testSerialize() {
    symfony_twig_bridge::mime::register();
    let mut email = TemplatedEmail::create(None, None);
    let context = php_array!["a" => Value::from("b")];
    let locale = "fr_FR";
    email
        .text_template(Some("text.txt.twig"))
        .unwrap()
        .html_template(Some("text.html.twig"))
        .unwrap()
        .context(context.clone())
        .unwrap()
        .locale(Some(locale))
        .unwrap();

    let serialized = serialize_message(&mut AnyMessage::from(email)).unwrap();
    let Some(AnyMessage::Email(email)) = unserialize_message(&serialized).unwrap() else {
        panic!("an e-mail")
    };
    assert_eq!(
        Some("text.txt.twig".to_owned()),
        email.get_text_template().unwrap()
    );
    assert_eq!(
        Some("text.html.twig".to_owned()),
        email.get_html_template().unwrap()
    );
    assert_eq!(context, email.get_context().unwrap());
    assert_eq!(Some(locale.to_owned()), email.get_locale().unwrap());
}

/// Whether a gadget's `__toString()` ran.
static FIRED: AtomicBool = AtomicBool::new(false);

/// `TemplatedEmailToStringGadget`: a `Stringable` whose `__toString()`
/// records that it ran.
#[derive(Debug)]
struct Gadget;

const GADGET: &str = "Symfony\\Bridge\\Twig\\Tests\\Mime\\TemplatedEmailToStringGadget";

impl PhpObject for Gadget {
    fn class(&self) -> &'static str {
        GADGET
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        FIRED.store(true, Ordering::SeqCst);
        Some(PhpString::from(""))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

#[rstest::rstest]
#[case::htmlTemplate(0)]
#[case::textTemplate(1)]
#[case::locale(4)]
fn testUnserializeRejectsObjectInTypedStringProperty(#[case] slot: i64) {
    let mut email = TemplatedEmail::create(None, None);
    email
        .html_template(Some("html.twig"))
        .unwrap()
        .text_template(Some("text.twig"))
        .unwrap()
        .locale(Some("en"))
        .unwrap();
    let mut data = serialize_message_data(&mut AnyMessage::from(email)).unwrap();
    data.insert(slot, Value::new_object(Gadget));
    let payload = serialize_payload(TemplatedEmail::CLASS, &data);
    FIRED.store(false, Ordering::SeqCst);

    symfony_twig_bridge::mime::register();
    let error = unserialize_message_with(&payload, |classes| {
        classes.allow_with(
            GADGET,
            Arc::new(|_| php2rs_compatibility_tools::value::value::new_object(Gadget)),
        );
    })
    .expect_err("Expected BadMethodCallException.");
    assert_eq!(Class::BadMethodCall, error.class());

    assert!(
        !FIRED.load(Ordering::SeqCst),
        "__toString gadget must not fire during unserialize"
    );
}

/// `$expectedJson`.
const EXPECTED_JSON: &str = include_str!("../fixtures/templated_email/symfony_serialize.txt");

/// `new Serializer([new ArrayDenormalizer(), new
/// MimeMessageNormalizer($propertyNormalizer), new ObjectNormalizer(null,
/// null, null, $extractor), $propertyNormalizer], [new JsonEncoder()])`.
fn serializer() -> Arc<Serializer> {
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

/// `json_encode(json_decode($json), \JSON_PRETTY_PRINT |
/// \JSON_UNESCAPED_SLASHES)` matches `$expectedJson`.
fn matches_expected(json: &PhpString) -> bool {
    let value = decode_object(json.as_bytes(), 512, false).unwrap();
    let pretty = encode(&value, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES, 512)
        .unwrap()
        .json
        .unwrap();
    string_matches_format(EXPECTED_JSON.as_bytes(), pretty.as_bytes())
}

#[test]
fn testSymfonySerialize() {
    symfony_twig_bridge::mime::register();
    // we don't add from/sender to check that validation is not triggered to serialize an email
    let mut e = TemplatedEmail::create(None, None);
    e.to(["you@example.com"]).unwrap();
    e.text_template(Some("email.txt.twig"))
        .unwrap()
        .html_template(Some("email.html.twig"))
        .unwrap()
        .locale(Some("en"))
        .unwrap()
        .context(php_array!["foo" => "bar"])
        .unwrap();
    e.add_part(DataPart::new("Some Text file", Some(b"test.txt".as_slice()), None, None).unwrap());
    let mut expected = e.clone();

    let mime_serializer = serializer();
    let context = php_array!["ignored_attributes" => php_array!["cachedBody"]];
    let value = mime::message_to_value(&AnyMessage::from(e)).unwrap();
    let serialized = mime_serializer.serialize(&value, "json", &context).unwrap();
    let first = matches_expected(&serialized);

    let n = mime_serializer
        .deserialize(
            &Value::String(serialized),
            TemplatedEmail::CLASS,
            "json",
            &PhpArray::new(),
        )
        .unwrap();
    let serialized = mime_serializer.serialize(&value, "json", &context).unwrap();
    let second = matches_expected(&serialized);

    let AnyMessage::Email(mut n) = mime::message_from_value(&n).unwrap() else {
        panic!("an Email")
    };
    n.from(["fabien@symfony.com"]).unwrap();
    expected.from(["fabien@symfony.com"]).unwrap();
    assert_eq!(
        (first, second, n.class(), expected.get_headers()),
        (true, true, TemplatedEmail::CLASS, n.get_headers())
    );
    assert_eq!(expected.get_body().unwrap(), n.get_body().unwrap());
}
