//! EmailTest.php at symfony/mime v8.2.3: testSymfonySerialize,
//! testSymfonySerializeKeepsDefaultEncodingInForms and
//! testSymfonyDeserializeKeepsEncodingOfPayloadNormalizedBeforeSymfony82.
//!
//! Upstream: symfony/mime Tests/EmailTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_serializer::{SerializerInterface, mime};
use symfony_mime::part::multipart::FormKey;
use symfony_mime::part::{DataPart, MultipartPart, Part};
use symfony_mime::{AnyMessage, Email};

use super::{pretty, serializer};

const EXPECTED_JSON: &str = r#"{
    "text": "Text content",
    "textCharset": "utf-8",
    "html": "HTML <b>content</b>",
    "htmlCharset": "utf-8",
    "attachments": [
        {
            "filename": "test.txt",
            "mediaType": "application",
            "body": "Some Text file",
            "charset": null,
            "subtype": "octet-stream",
            "disposition": "attachment",
            "name": "test.txt",
            "encoding": null,
            "headers": [],
            "class": "Symfony\\Component\\Mime\\Part\\DataPart"
        }
    ],
    "headers": {
        "to": [
            {
                "addresses": [
                    {
                        "address": "you@example.com",
                        "name": ""
                    }
                ],
                "name": "To",
                "lineLength": 76,
                "lang": null,
                "charset": "utf-8"
            }
        ]
    },
    "body": null,
    "class": "Symfony\\Component\\Mime\\Email"
}"#;

#[test]
fn testSymfonySerialize() {
    // we don't add from/sender to check that validation is not triggered to serialize an email
    let mut e = Email::default();
    e.to(["you@example.com"]).unwrap();
    e.text(Some("Text content".into()), "utf-8").unwrap();
    e.html(Some("HTML <b>content</b>".into()), "utf-8").unwrap();
    e.add_part(DataPart::new("Some Text file", Some(b"test.txt".as_slice()), None, None).unwrap());
    let mut expected = e.clone();

    let mime_serializer = serializer();
    let context = php_array!["ignored_attributes" => php_array!["cachedBody"]];
    let value = mime::message_to_value(&AnyMessage::from(e)).unwrap();
    let serialized = mime_serializer.serialize(&value, "json", &context).unwrap();
    assert_eq!(EXPECTED_JSON, pretty(&serialized));

    let n = mime_serializer
        .deserialize(
            &php2rs_compatibility_tools::value::Value::String(serialized),
            Email::CLASS,
            "json",
            &PhpArray::new(),
        )
        .unwrap();
    let serialized = mime_serializer.serialize(&value, "json", &context).unwrap();
    assert_eq!(EXPECTED_JSON, pretty(&serialized));

    let AnyMessage::Email(mut n) = mime::message_from_value(&n).unwrap() else {
        panic!("an Email")
    };
    n.from(["fabien@symfony.com"]).unwrap();
    expected.from(["fabien@symfony.com"]).unwrap();
    assert_eq!(expected.get_headers(), n.get_headers());
    assert_eq!(expected.get_body().unwrap(), n.get_body().unwrap());
}

/// `(new Email())->to('you@example.com')->text('Text content')` with these
/// attachments, normalized to JSON.
fn serialized_email(attachments: Vec<DataPart>) -> PhpString {
    let mut e = Email::default();
    e.to(["you@example.com"]).unwrap();
    e.text(Some("Text content".into()), "utf-8").unwrap();
    for attachment in attachments {
        e.add_part(attachment);
    }
    let value = mime::message_to_value(&AnyMessage::from(e)).unwrap();
    serializer()
        .serialize(&value, "json", &PhpArray::new())
        .unwrap()
}

/// The transfer encodings of the attachments of the normalized email, in a
/// `FormDataPart`.
fn encodings_in_a_form(json: PhpString) -> Vec<String> {
    let n = serializer()
        .deserialize(&Value::String(json), Email::CLASS, "json", &PhpArray::new())
        .unwrap();
    let AnyMessage::Email(n) = mime::message_from_value(&n).unwrap() else {
        panic!("an Email")
    };
    let fields = (0..)
        .zip(n.get_attachments())
        .map(|(i, part)| (FormKey::Int(i), part.into()));
    let parts = MultipartPart::form_data(fields).get_parts().unwrap();
    parts
        .iter()
        .map(|part: &Part| {
            let headers = part.get_prepared_headers().unwrap();
            let encoding = headers.get("Content-Transfer-Encoding").unwrap();
            String::from_utf8(encoding.get_body_as_string().unwrap()).unwrap()
        })
        .collect()
}

fn text_file(name: &str, encoding: Option<&str>) -> DataPart {
    DataPart::new("Some Text file", Some(name.as_bytes()), None, encoding).unwrap()
}

#[test]
fn testSymfonySerializeKeepsDefaultEncodingInForms() {
    let json = serialized_email(vec![
        text_file("default.txt", None),
        text_file("explicit.txt", Some("base64")),
    ]);
    assert_eq!(vec!["8bit", "base64"], encodings_in_a_form(json));
}

#[test]
fn testSymfonyDeserializeKeepsEncodingOfPayloadNormalizedBeforeSymfony82() {
    let json = serialized_email(vec![text_file("default.txt", None)]);
    // payloads normalized before Symfony 8.2 contain the resolved encoding, which cannot be told apart from an explicit one
    let json = json.to_string_lossy();
    assert_eq!(1, json.matches("\"encoding\":null").count());
    let json = json.replace("\"encoding\":null", "\"encoding\":\"base64\"");

    assert_eq!(vec!["base64"], encodings_in_a_form(json.as_str().into()));
}
