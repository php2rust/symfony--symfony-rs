//! Port of Symfony\Component\WebLink\Tests\LinkTemplateHeaderSerializerTest.php.
//!
//! Upstream: symfony/web-link Tests/LinkTemplateHeaderSerializerTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_web_link::exception::INVALID_ARGUMENT_EXCEPTION;
use php2rs_rustfony_web_link::{Link, LinkTemplateHeaderSerializer};

fn serialize(links: &[Link]) -> Result<Option<String>, Thrown> {
    LinkTemplateHeaderSerializer::new().serialize(links)
}

fn assert_serialized(expected: &str, links: &[Link]) {
    assert_eq!(Some(expected), serialize(links).unwrap().as_deref());
}

fn item() -> Link {
    Link::new(Some("item"), "/{id}")
}

#[test]
fn testSerializeEmpty() {
    assert_eq!(None, serialize(&[]).unwrap());
}

#[test]
fn testSerialize() {
    assert_serialized(
        r#""/{username}"; rel="item""#,
        &[Link::new(Some("item"), "/{username}")],
    );
}

#[test]
fn testSerializeSeveralTemplates() {
    assert_serialized(
        r#""/{username}"; rel="item", "/{username}{?format}"; rel="alternate next""#,
        &[
            Link::new(Some("item"), "/{username}"),
            Link::new(Some("alternate"), "/{username}{?format}").with_rel("next"),
        ],
    );
}

#[test]
fn testSerializeTemplatedAnchor() {
    assert_serialized(
        r##""/books/{book_id}/author"; rel="author"; anchor="#{book_id}""##,
        &[Link::new(Some("author"), "/books/{book_id}/author")
            .with_attribute("anchor", "#{book_id}")],
    );
}

#[test]
fn testSerializeVarBase() {
    assert_serialized(
        r#""/widgets/{widget_id}"; rel="https://example.org/rel/widget"; var-base="https://example.org/vars/""#,
        &[Link::new(
            Some("https://example.org/rel/widget"),
            "/widgets/{widget_id}",
        )
        .with_attribute("var-base", "https://example.org/vars/")],
    );
}

#[test]
fn testSerializeNonAsciiAttributeAsADisplayString() {
    assert_serialized(
        r#""/authors/{id}"; rel="author"; title=%"Bj%c3%b6rn J%c3%a4rnsida""#,
        &[Link::new(Some("author"), "/authors/{id}").with_attribute("title", "Björn Järnsida")],
    );
}

#[test]
fn testSerializeEscapesStrings() {
    assert_serialized(
        r#""/{id}"; rel="item"; title="a \"quoted\" \\ value""#,
        &[item().with_attribute("title", r#"a "quoted" \ value"#)],
    );
}

#[test]
fn testSerializeNonPrintableAttributeAsADisplayString() {
    assert_serialized(
        r#""/{id}"; rel="item"; title=%"Hello%0a""#,
        &[item().with_attribute("title", "Hello\n")],
    );
}

#[test]
fn testSerializeBooleanAttributes() {
    assert_serialized(
        r#""/{id}"; rel="item"; nopush"#,
        &[item()
            .with_attribute("nopush", true)
            .with_attribute("nofollow", false)],
    );
}

#[test]
fn testSerializeRepeatedAttributes() {
    assert_serialized(
        r#""/{id}"; rel="item"; hreflang="fr"; hreflang="de""#,
        &[item().with_attribute(
            "hreflang",
            PhpArray::list([Value::from("fr"), Value::from("de")]),
        )],
    );
}

#[test]
fn testSerializeLowercasesAttributeNames() {
    assert_serialized(
        r#""/{id}"; rel="item"; title="Hello""#,
        &[item().with_attribute("Title", "Hello")],
    );
}

#[test]
fn testSerializeWithoutRel() {
    assert_serialized(r#""/{id}""#, &[Link::new(None, "/{id}")]);
}

#[test]
fn testSerializeSkipsLinksThatAreNotTemplated() {
    assert_serialized(
        r#""/{id}"; rel="item""#,
        &[Link::new(Some("preload"), "/style.css"), item()],
    );
}

#[test]
fn testSerializeThrowsOnAnInvalidParameterKey() {
    let error = serialize(&[item().with_attribute("0invalid", "value")]).unwrap_err();

    assert_eq!(INVALID_ARGUMENT_EXCEPTION, error.class);
    assert_eq!(
        "The \"0invalid\" target attribute cannot be serialized as a structured field parameter key.",
        error.message.to_string_lossy()
    );
}

#[test]
fn testSerializeThrowsOnANonUtf8Value() {
    let title = Value::String(PhpString::from(&b"Bj\xf6rn"[..]));
    let error = serialize(&[item().with_attribute("title", title)]).unwrap_err();

    assert_eq!(INVALID_ARGUMENT_EXCEPTION, error.class);
    assert_eq!(
        "Non-ASCII strings must be encoded in UTF-8 to be serialized as structured field display strings.",
        error.message.to_string_lossy()
    );
}
