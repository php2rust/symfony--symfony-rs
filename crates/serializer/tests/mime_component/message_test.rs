//! MessageTest.php at symfony/mime v8.2.2: testSymfonySerialize.
//!
//! Upstream: symfony/mime Tests/MessageTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_serializer::{SerializerInterface, mime};
use symfony_mime::header::Headers;
use symfony_mime::part::{DataPart, MultipartPart, Part, TextPart};
use symfony_mime::{AnyMessage, Message};

use super::{pretty, serializer};

/// The upstream format, whose `%A` (after each `encoding`) matches
/// nothing here: PHP gives no more members there either.
const EXPECTED_JSON: &str = r#"{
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
    "body": {
        "boundary": null,
        "parts": [
            {
                "boundary": null,
                "parts": [
                    {
                        "body": "Text content",
                        "charset": "utf-8",
                        "subtype": "plain",
                        "disposition": null,
                        "name": null,
                        "encoding": null,
                        "headers": [],
                        "class": "Symfony\\Component\\Mime\\Part\\TextPart"
                    },
                    {
                        "body": "HTML content",
                        "charset": "utf-8",
                        "subtype": "html",
                        "disposition": null,
                        "name": null,
                        "encoding": null,
                        "headers": [],
                        "class": "Symfony\\Component\\Mime\\Part\\TextPart"
                    }
                ],
                "headers": [],
                "class": "Symfony\\Component\\Mime\\Part\\Multipart\\AlternativePart"
            },
            {
                "filename": "text.txt",
                "mediaType": "application",
                "body": "text data",
                "charset": null,
                "subtype": "octet-stream",
                "disposition": "attachment",
                "name": "text.txt",
                "encoding": null,
                "headers": [],
                "class": "Symfony\\Component\\Mime\\Part\\DataPart"
            }
        ],
        "headers": {
            "foo": [
                {
                    "value": "bar",
                    "name": "foo",
                    "lineLength": 76,
                    "lang": null,
                    "charset": "utf-8"
                }
            ]
        },
        "class": "Symfony\\Component\\Mime\\Part\\Multipart\\MixedPart"
    },
    "class": "Symfony\\Component\\Mime\\Message"
}"#;

#[test]
fn testSymfonySerialize() {
    // we don't add from/sender to check that it's not needed to serialize an email
    let mut body = MultipartPart::mixed([
        Part::Multipart(MultipartPart::alternative([
            Part::Text(TextPart::plain("Text content").unwrap()),
            Part::Text(TextPart::new("HTML content", Some("utf-8"), "html", None).unwrap()),
        ])),
        Part::Data(DataPart::new("text data", Some(b"text.txt".as_slice()), None, None).unwrap()),
    ]);
    body.get_headers_mut().add_header("foo", "bar").unwrap();
    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header("To", ["you@example.com"])
        .unwrap();
    let e = Message::new(Some(headers), Some(Part::Multipart(body)));
    let expected = e.clone();

    let mime_serializer = serializer();
    let value = mime::message_to_value(&AnyMessage::from(e)).unwrap();
    let serialized = mime_serializer
        .serialize(&value, "json", &PhpArray::new())
        .unwrap();
    assert_eq!(EXPECTED_JSON, pretty(&serialized));

    let n = mime_serializer
        .deserialize(
            &php2rs_compatibility_tools::value::Value::String(serialized),
            Message::CLASS,
            "json",
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(
        AnyMessage::from(expected),
        mime::message_from_value(&n).unwrap()
    );

    let serialized = mime_serializer
        .serialize(&value, "json", &PhpArray::new())
        .unwrap();
    assert_eq!(EXPECTED_JSON, pretty(&serialized));
}
