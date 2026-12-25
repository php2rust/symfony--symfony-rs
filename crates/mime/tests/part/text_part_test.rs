//! TextPartTest.php at symfony/mime v8.1.10. A resource is a
//! `symfony_mime::stream::Stream`. testConstructorWithNonStringOrResource
//! is `n/a` (Rust's types refuse a `stdClass` body). The `serialize()`
//! tests use `symfony_mime::serialization`.
//!
//! Upstream: symfony/mime Tests/Part/TextPartTest.php

use std::io::Read;
use std::sync::Arc;

use php_value::{PhpArray, Value, base64};
use rstest::rstest;
use symfony_mime::Class;
use symfony_mime::encoder::{ContentEncoderInterface, EncoderInterface};
use symfony_mime::part::{File, Part, TextPart};
use symfony_mime::serialization::{
    serialize_part, serialize_part_data, serialize_payload, unserialize_part,
};
use symfony_mime::stream::Stream;

use super::{headers, join, parameterized, unstructured};
use crate::common::{fixture, gadget, std_class};

#[test]
fn testConstructor() {
    let p = TextPart::plain("content").unwrap();
    assert_eq!(b"content".to_vec(), p.get_body().unwrap());
    assert_eq!(b"content".to_vec(), p.body_to_string().unwrap());
    assert_eq!(b"content".to_vec(), join(p.body_to_iterable().unwrap()));
    // bodyToIterable() can be called several times
    assert_eq!(b"content".to_vec(), join(p.body_to_iterable().unwrap()));
    assert_eq!("text", p.get_media_type());
    assert_eq!("plain", p.get_media_subtype());

    let p = TextPart::new("content", None, "html", None).unwrap();
    assert_eq!("html", p.get_media_subtype());
}

#[test]
fn testConstructorWithResource() {
    let f = Stream::memory("content");
    f.rewind().unwrap();
    let p = TextPart::plain(f.clone()).unwrap();
    assert_eq!(b"content".to_vec(), p.get_body().unwrap());
    assert_eq!(b"content".to_vec(), p.body_to_string().unwrap());
    assert_eq!(b"content".to_vec(), join(p.body_to_iterable().unwrap()));
    f.close();
}

#[test]
fn testConstructorWithFile() {
    let p = TextPart::plain(File::new(fixture("content.txt"), None)).unwrap();
    assert_eq!(b"content".to_vec(), p.get_body().unwrap());
    assert_eq!(b"content".to_vec(), p.body_to_string().unwrap());
    assert_eq!(b"content".to_vec(), join(p.body_to_iterable().unwrap()));
}

#[test]
fn testConstructorWithUnknownFile() {
    let p = TextPart::plain(File::new(fixture("unknown.txt"), None)).unwrap();

    // Exception should be thrown only when the body is accessed
    let error = p.get_body().unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\InvalidArgumentException"));
    assert!(error.message().contains("Failed to open stream"), "{error}");
}

#[test]
fn testHeaders() {
    let p = TextPart::plain("content").unwrap();
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "text/plain", &[("charset", "utf-8")]),
            unstructured("Content-Transfer-Encoding", "quoted-printable"),
        ]),
        p.get_prepared_headers().unwrap()
    );

    let p = TextPart::new("content", Some("iso-8859-1"), "plain", None).unwrap();
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "text/plain", &[("charset", "iso-8859-1")]),
            unstructured("Content-Transfer-Encoding", "quoted-printable"),
        ]),
        p.get_prepared_headers().unwrap()
    );
}

#[test]
fn testEncoding() {
    let p = TextPart::new("content", Some("utf-8"), "plain", Some("base64")).unwrap();
    assert_eq!(
        base64::encode(b"content").into_bytes(),
        p.body_to_string().unwrap()
    );
    assert_eq!(
        base64::encode(b"content").into_bytes(),
        join(p.body_to_iterable().unwrap())
    );
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "text/plain", &[("charset", "utf-8")]),
            unstructured("Content-Transfer-Encoding", "base64"),
        ]),
        p.get_prepared_headers().unwrap()
    );
}

/// A stub that only answers `getName()`.
struct NamedEncoder(&'static str);

impl EncoderInterface for NamedEncoder {
    fn encode_string(
        &self,
        _: &[u8],
        _: Option<&str>,
        _: i64,
        _: i64,
    ) -> symfony_mime::Result<Vec<u8>> {
        Ok(Vec::new())
    }
}

impl ContentEncoderInterface for NamedEncoder {
    fn encode_byte_stream(&self, _: &mut dyn Read, _: i64) -> symfony_mime::Result<Vec<Vec<u8>>> {
        Ok(Vec::new())
    }

    fn get_name(&self) -> &'static str {
        self.0
    }
}

/// The test's anonymous `upper_encoder` class (`string.toupper` filter).
struct UpperEncoder;

impl EncoderInterface for UpperEncoder {
    fn encode_string(
        &self,
        string: &[u8],
        _: Option<&str>,
        _: i64,
        _: i64,
    ) -> symfony_mime::Result<Vec<u8>> {
        Ok(string.to_ascii_uppercase())
    }
}

impl ContentEncoderInterface for UpperEncoder {
    fn encode_byte_stream(
        &self,
        stream: &mut dyn Read,
        _: i64,
    ) -> symfony_mime::Result<Vec<Vec<u8>>> {
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).unwrap();
        Ok(bytes
            .chunks(16372)
            .map(<[u8]>::to_ascii_uppercase)
            .collect())
    }

    fn get_name(&self) -> &'static str {
        "upper_encoder"
    }
}

#[test]
fn testCustomEncoderNeedsToRegisterFirst() {
    // The stub only answers getName(); the encoder testCustomEncoding
    // registers under the same name (one registry for the test binary).
    TextPart::add_encoder(Arc::new(UpperEncoder)).unwrap();
    let error = TextPart::new(
        "content",
        Some("utf-8"),
        "plain",
        Some("this_encoding_does_not_exist"),
    )
    .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "The encoding must be one of \"quoted-printable\", \"base64\", \"8bit\", \"upper_encoder\" (\"this_encoding_does_not_exist\" given).",
        error.message()
    );
}

#[test]
fn testOverwriteDefaultEncoder() {
    let error = TextPart::add_encoder(Arc::new(NamedEncoder("base64"))).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "You are not allowed to change the default encoders (\"quoted-printable\", \"base64\", and \"8bit\").",
        error.message()
    );
}

#[test]
fn testCustomEncoding() {
    TextPart::add_encoder(Arc::new(UpperEncoder)).unwrap();
    let p = TextPart::new("content", Some("utf-8"), "plain", Some("upper_encoder")).unwrap();
    assert_eq!(b"CONTENT".to_vec(), p.body_to_string().unwrap());
    assert_eq!(b"CONTENT".to_vec(), join(p.body_to_iterable().unwrap()));
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "text/plain", &[("charset", "utf-8")]),
            unstructured("Content-Transfer-Encoding", "upper_encoder"),
        ]),
        p.get_prepared_headers().unwrap()
    );
}

#[test]
fn testSerialize() {
    let mut p = TextPart::plain(Stream::memory("Text content")).unwrap();
    p.get_headers_mut().add_text_header("foo", "bar").unwrap();
    let expected = p.clone();
    let mut p = Part::Text(p);
    let n = unserialize_part(&serialize_part(&mut p).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(expected.to_string().unwrap(), p.to_string().unwrap());
    assert_eq!(expected.to_string().unwrap(), n.to_string().unwrap());
}

/// `(new TextPart('body content'))->__serialize()`.
fn template() -> PhpArray {
    serialize_part_data(&mut TextPart::plain("body content").unwrap().into()).unwrap()
}

/// `provideTrampolineKeys()`.
const TRAMPOLINE_KEYS: [&str; 5] = ["charset", "subtype", "disposition", "name", "encoding"];

#[test]
fn testUnserializeRejectsObjectInTypedStringProperty() {
    for key in TRAMPOLINE_KEYS {
        let mut template = template();
        template.insert(key, gadget("TextPartTestToStringGadget"));
        let e = unserialize_part(&serialize_payload(TextPart::CLASS, &template)).unwrap_err();
        assert_eq!(Class::BadMethodCall, e.class(), "{key}");
    }
}

/// `provideNonStringValues()`.
fn non_string_values() -> Vec<(String, &'static str, Value)> {
    let mut values = Vec::new();
    for key in TRAMPOLINE_KEYS {
        values.push((format!("{key} int"), key, Value::Int(123)));
        values.push((format!("{key} object"), key, std_class()));
    }
    values.push(("subtype null".to_owned(), "subtype", Value::Null));
    values.push(("encoding null".to_owned(), "encoding", Value::Null));
    values
}

#[test]
fn testUnserializeRejectsNonStringValue() {
    for (name, key, value) in non_string_values() {
        let mut template = template();
        template.insert(key, value);
        let e = unserialize_part(&serialize_payload(TextPart::CLASS, &template)).unwrap_err();
        assert_eq!(Class::BadMethodCall, e.class(), "{name}");
    }
}

#[rstest]
#[case::empty(b"")]
#[case::zero(b"0")]
#[case::multiple_zeros(b"00")]
#[case::non_empty(b"content")]
fn testResourceBody(#[case] body: &[u8]) {
    let f = Stream::memory(body);
    f.rewind().unwrap();
    let p = TextPart::plain(f.clone()).unwrap();

    assert_eq!(body, p.get_body().unwrap());
    assert_eq!(body, p.body_to_string().unwrap());
    assert_eq!(body, join(p.body_to_iterable().unwrap()));
    let serialized = serialize_part(&mut Part::Text(p)).unwrap();
    let Some(Part::Text(p)) = unserialize_part(&serialized).unwrap() else {
        panic!("a text part");
    };
    assert_eq!(body, p.get_body().unwrap());
    f.close();
}

#[test]
fn testZeroName() {
    let mut p = TextPart::plain("content").unwrap();
    let names = |p: &TextPart| {
        let headers = p.get_prepared_headers().unwrap();
        ["Content-Type", "Content-Disposition"]
            .map(|header| headers.get_header_parameter(header, "name").unwrap())
    };

    p.set_name("0").set_disposition("attachment");
    assert_eq!([Some(b"0".to_vec()), Some(b"0".to_vec())], names(&p));

    p.set_disposition("form-data");
    assert_eq!([Some(Vec::new()), Some(b"0".to_vec())], names(&p));
}
