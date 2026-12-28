//! Port of Symfony\Component\WebLink\Tests\JsonLinksetSerializerTest.php.
//!
//! Upstream: symfony/web-link Tests/JsonLinksetSerializerTest.php

use php2rs_compatibility_tools::value::json::{JSON_THROW_ON_ERROR, JSON_UNESCAPED_SLASHES};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, json};
use php2rs_rustfony_web_link::exception::INVALID_ARGUMENT_EXCEPTION;
use php2rs_rustfony_web_link::{JsonLinksetSerializer, Link};

fn next() -> Link {
    Link::new(Some("next"), "https://example.com/foo")
}

fn bar(rel: &str, href: &str) -> Link {
    Link::new(Some(rel), href).with_attribute("anchor", "https://example.net/bar")
}

fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|value| Value::from(*value)))
}

fn serialize(links: &[Link], flags: i64) -> Result<String, Thrown> {
    JsonLinksetSerializer::new().serialize(links, flags)
}

/// `assertJsonStringEqualsJsonString($expected, $serializer->serialize($links))`.
fn assert_serialized(expected: &str, links: &[Link]) {
    let decode = |document: &str| json::decode_assoc(document.as_bytes(), 512, false).unwrap();
    assert_eq!(decode(expected), decode(&serialize(links, 0).unwrap()));
}

#[test]
fn testSerializeEmpty() {
    assert_eq!(r#"{"linkset":[]}"#, serialize(&[], 0).unwrap());
}

#[test]
fn testSerializeSingleLink() {
    assert_serialized(
        r#"{"linkset": [
            {"anchor": "https://example.net/bar", "next": [{"href": "https://example.com/foo"}]}
        ]}"#,
        &[bar("next", "https://example.com/foo")],
    );
}

#[test]
fn testSerializeGroupsLinksSharingTheSameContextAndRelation() {
    assert_serialized(
        r#"{"linkset": [
            {"anchor": "https://example.net/bar", "item": [
                {"href": "https://example.com/foo1"},
                {"href": "https://example.com/foo2"}
            ]}
        ]}"#,
        &[
            bar("item", "https://example.com/foo1"),
            bar("item", "https://example.com/foo2"),
        ],
    );
}

#[test]
fn testSerializeSplitsDistinctContexts() {
    assert_serialized(
        r#"{"linkset": [
            {"anchor": "https://example.net/bar", "next": [{"href": "https://example.com/foo1"}]},
            {"anchor": "https://example.net/boo", "https://example.com/relations/baz": [{"href": "https://example.com/foo2"}]}
        ]}"#,
        &[
            bar("next", "https://example.com/foo1"),
            Link::new(
                Some("https://example.com/relations/baz"),
                "https://example.com/foo2",
            )
            .with_attribute("anchor", "https://example.net/boo"),
        ],
    );
}

#[test]
fn testSerializeWithoutAnchorOmitsTheContext() {
    assert_serialized(
        r#"{"linkset": [{"next": [{"href": "https://example.com/foo"}]}]}"#,
        &[next()],
    );
}

#[test]
fn testSerializeDistinguishesAnEmptyAnchorFromNoAnchor() {
    assert_serialized(
        r#"{"linkset": [
            {"anchor": "", "next": [{"href": "https://example.com/foo"}]},
            {"next": [{"href": "https://example.com/bar"}]}
        ]}"#,
        &[
            next().with_attribute("anchor", ""),
            Link::new(Some("next"), "https://example.com/bar"),
        ],
    );
}

#[test]
fn testSerializeNumericAnchor() {
    assert_serialized(
        r#"{"linkset":[{"anchor":"123","next":[{"href":"https://example.com/foo"}]}]}"#,
        &[next().with_attribute("anchor", "123")],
    );
}

#[test]
fn testSerializeRepeatsMultipleRelations() {
    assert_serialized(
        r#"{"linkset": [
            {
                "alternate": [{"href": "https://example.com/foo"}],
                "next": [{"href": "https://example.com/foo"}]
            }
        ]}"#,
        &[Link::new(Some("alternate"), "https://example.com/foo").with_rel("next")],
    );
}

#[test]
fn testSerializeTargetAttributesDefinedByWebLinking() {
    assert_serialized(
        r#"{"linkset": [
            {"anchor": "https://example.net/bar", "next": [{
                "href": "https://example.com/foo",
                "type": "text/html",
                "hreflang": ["en", "de"],
                "media": "screen"
            }]}
        ]}"#,
        &[bar("next", "https://example.com/foo")
            .with_attribute("type", "text/html")
            .with_attribute("hreflang", list(&["en", "de"]))
            .with_attribute("media", "screen")],
    );
}

#[test]
fn testSerializeWrapsSingleValuedHreflangInAnArray() {
    assert_serialized(
        r#"{"linkset":[{"next":[{"href":"https://example.com/foo","hreflang":["en"]}]}]}"#,
        &[next().with_attribute("hreflang", "en")],
    );
}

#[test]
fn testSerializeKeepsOnlyTheFirstValueOfNonRepeatableAttributes() {
    assert_serialized(
        r#"{"linkset":[{"next":[{"href":"https://example.com/foo","type":"text/html"}]}]}"#,
        &[next().with_attribute("type", list(&["text/html", "text/plain"]))],
    );
}

#[test]
fn testSerializeInternationalizedTargetAttributes() {
    assert_serialized(
        r#"{"linkset": [
            {"anchor": "https://example.net/bar", "next": [{
                "href": "https://example.com/foo",
                "title": "Next chapter",
                "title*": [{"value": "nächstes Kapitel", "language": "de"}]
            }]}
        ]}"#,
        &[bar("next", "https://example.com/foo")
            .with_attribute("title", "Next chapter")
            .with_attribute("title*", "UTF-8'de'n%c3%a4chstes%20Kapitel")],
    );
}

#[test]
fn testSerializeInternationalizedTargetAttributeWithoutLanguage() {
    assert_serialized(
        r#"{"linkset":[{"next":[{"href":"https://example.com/foo","title*":[{"value":"Next chapter"}]}]}]}"#,
        &[next().with_attribute("title*", "UTF-8''Next%20chapter")],
    );
}

#[test]
fn testSerializeExtensionTargetAttributesAsArrays() {
    assert_serialized(
        r#"{"linkset": [
            {"anchor": "https://example.net/bar", "next": [{
                "href": "https://example.com/foo",
                "type": "text/html",
                "foo": ["foovalue"],
                "bar": ["barone", "bartwo"],
                "baz*": [{"value": "bazvalue", "language": "en"}]
            }]}
        ]}"#,
        &[bar("next", "https://example.com/foo")
            .with_attribute("type", "text/html")
            .with_attribute("foo", "foovalue")
            .with_attribute("bar", list(&["barone", "bartwo"]))
            .with_attribute("baz*", "UTF-8'en'bazvalue")],
    );
}

#[test]
fn testSerializeBooleanAttributes() {
    assert_serialized(
        r#"{"linkset":[{"preload":[{"href":"https://example.com/foo","nopush":[""]}]}]}"#,
        &[Link::new(Some("preload"), "https://example.com/foo")
            .with_attribute("nopush", true)
            .with_attribute("nofollow", false)],
    );
}

#[test]
fn testSerializeSkipsTemplatedLinks() {
    assert_serialized(
        r#"{"linkset":[{"next":[{"href":"https://example.com/foo"}]}]}"#,
        &[
            Link::new(Some("item"), "https://example.com/users/{id}"),
            next(),
        ],
    );
}

#[test]
fn testSerializeSkipsLinksWithoutARelationType() {
    assert_serialized(
        r#"{"linkset":[{"next":[{"href":"https://example.com/bar"}]}]}"#,
        &[
            Link::new(None, "https://example.com/foo"),
            Link::new(Some("next"), "https://example.com/bar"),
        ],
    );
}

#[test]
fn testSerializeTreatsAFalseAnchorAsAbsent() {
    assert_serialized(
        r#"{"linkset":[{"next":[{"href":"https://example.com/foo"}]}]}"#,
        &[next().with_attribute("anchor", false)],
    );
}

#[test]
fn testSerializeThrowsOnTheAnchorRelationType() {
    let error = serialize(&[bar("anchor", "https://example.com/foo")], 0).unwrap_err();

    assert_eq!(INVALID_ARGUMENT_EXCEPTION, error.class);
    assert_eq!(
        "A link with the \"anchor\" relation type cannot be represented in an \"application/linkset+json\" document.",
        error.message.to_string_lossy()
    );
}

fn malformed() -> Link {
    Link::new(Some("next"), "/foo")
        .with_attribute("title", Value::String(PhpString::from(&b"\xb1\x31"[..])))
}

#[test]
fn testSerializeThrowsWhenTheLinksCannotBeEncoded() {
    let error = serialize(&[malformed()], 0).unwrap_err();

    assert_eq!(INVALID_ARGUMENT_EXCEPTION, error.class);
    assert_eq!(
        "The link set cannot be serialized to JSON: \"Malformed UTF-8 characters, possibly incorrectly encoded\".",
        error.message.to_string_lossy()
    );
}

#[test]
fn testSerializeThrowsWhenTheLinksCannotBeEncodedWhateverTheFlags() {
    let error = serialize(&[malformed()], JSON_THROW_ON_ERROR).unwrap_err();

    assert_eq!(INVALID_ARGUMENT_EXCEPTION, error.class);
}

#[test]
fn testSerializeForwardsJsonEncodeFlags() {
    let links = [next()];

    let unescaped = serialize(&links, JSON_UNESCAPED_SLASHES).unwrap();
    assert!(unescaped.contains("https://example.com/foo"), "{unescaped}");
    let escaped = serialize(&links, 0).unwrap();
    assert!(escaped.contains(r"https:\/\/example.com\/foo"), "{escaped}");
}
