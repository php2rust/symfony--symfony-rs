//! EmailTest.php at symfony/mime v8.1.10: testSymfonySerialize.
//!
//! Upstream: symfony/mime Tests/EmailTest.php

use php_value::{PhpArray, php_array};
use symfony_mime::part::DataPart;
use symfony_mime::{AnyMessage, Email};
use symfony_serializer::{SerializerInterface, mime};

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
            "encoding": "base64",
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
            &php_value::Value::String(serialized),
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
