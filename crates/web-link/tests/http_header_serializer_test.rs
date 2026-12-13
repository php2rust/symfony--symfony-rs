//! Port of Symfony\Component\WebLink\Tests\HttpHeaderSerializerTest.php.
//!
//! Upstream: symfony/web-link Tests/HttpHeaderSerializerTest.php

use php_value::{PhpArray, PhpString, Value};
use symfony_web_link::{HttpHeaderSerializer, Link};

fn string(s: &str) -> Value {
    Value::String(PhpString::from(s))
}

#[test]
fn testSerialize() {
    let serializer = HttpHeaderSerializer::new();
    let links = [
        Link::new(Some("prerender"), "/1"),
        Link::new(Some("dns-prefetch"), "/2").with_attribute("pr", 0.7),
        Link::new(Some("preload"), "/3")
            .with_attribute("as", "script")
            .with_attribute("nopush", false),
        Link::new(Some("preload"), "/4")
            .with_attribute("as", "image")
            .with_attribute("nopush", true),
        Link::new(Some("alternate"), "/5")
            .with_rel("next")
            .with_attribute(
                "hreflang",
                Value::Array(PhpArray::list([string("fr"), string("de")])),
            )
            .with_attribute("title", "Hello"),
    ];

    assert_eq!(
        Some(PhpString::from(
            "</1>; rel=\"prerender\",</2>; rel=\"dns-prefetch\"; pr=\"0.7\",</3>; rel=\"preload\"; as=\"script\",</4>; rel=\"preload\"; as=\"image\"; nopush,</5>; rel=\"alternate next\"; hreflang=\"fr\"; hreflang=\"de\"; title=\"Hello\""
        )),
        serializer.serialize(&links).unwrap()
    );
}

#[test]
fn testSerializeEmpty() {
    let serializer = HttpHeaderSerializer::new();

    assert_eq!(None, serializer.serialize(&[]).unwrap());
}

#[test]
fn testSerializeDoubleQuotesInAttributeValue() {
    let serializer = HttpHeaderSerializer::new();

    assert_eq!(
        Some(PhpString::from(
            r#"</foo>; rel="alternate"; title="\"escape me\" \"already escaped\" \"\"\"""#
        )),
        serializer
            .serialize(&[Link::new(Some("alternate"), "/foo")
                .with_attribute("title", r#""escape me" \"already escaped\" ""\""#)])
            .unwrap()
    );
}
