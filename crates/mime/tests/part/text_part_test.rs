//! TextPartTest.php at symfony/mime v8.2.3. A resource is a
//! `php2rs_rustfony_mime::stream::Stream`. testConstructorWithNonStringOrResource
//! is `n/a` (Rust's types refuse a `stdClass` body). The `serialize()`
//! tests use `php2rs_rustfony_mime::serialization`.
//!
//! Upstream: symfony/mime Tests/Part/TextPartTest.php

use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, base64};
use php2rs_rustfony_mime::Class;
use php2rs_rustfony_mime::encoder::{ContentEncoderInterface, EncoderInterface};
use php2rs_rustfony_mime::part::{File, Part, TextPart};
use php2rs_rustfony_mime::serialization::{
    serialize_part, serialize_part_data, serialize_payload, unserialize_part,
};
use php2rs_rustfony_mime::stream::Stream;
use rstest::rstest;

use super::{headers, join, parameterized, unstructured};
use crate::common::{failing_stream, fixture, gadget, pipe, stalled_stream, std_class};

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
    ) -> php2rs_rustfony_mime::Result<Vec<u8>> {
        Ok(Vec::new())
    }
}

impl ContentEncoderInterface for NamedEncoder {
    fn encode_byte_stream(
        &self,
        _: &mut dyn Read,
        _: i64,
    ) -> php2rs_rustfony_mime::Result<Vec<Vec<u8>>> {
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
    ) -> php2rs_rustfony_mime::Result<Vec<u8>> {
        Ok(string.to_ascii_uppercase())
    }
}

impl ContentEncoderInterface for UpperEncoder {
    fn encode_byte_stream(
        &self,
        stream: &mut dyn Read,
        _: i64,
    ) -> php2rs_rustfony_mime::Result<Vec<Vec<u8>>> {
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
        "The encoding must be one of \"quoted-printable\", \"base64\", \"8bit\", \"binary\", \"upper_encoder\" (\"this_encoding_does_not_exist\" given).",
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

#[rstest]
#[case::default(None, "quoted-printable")]
#[case::explicit_default(Some("quoted-printable"), "quoted-printable")]
#[case::explicit_other(Some("base64"), "base64")]
fn testUnserializePayloadWithoutExplicitEncodingKeepsEncoding(
    #[case] encoding: Option<&str>,
    #[case] expected: &str,
) {
    // payloads serialized before Symfony 8.2 have no "explicitEncoding" key
    let original = TextPart::new("content", Some("utf-8"), "plain", encoding).unwrap();
    let mut data = serialize_part_data(&mut original.clone().into()).unwrap();
    assert!(data.remove(&"explicitEncoding".into()).is_some());

    let Some(Part::Text(p)) = unserialize_part(&serialize_payload(TextPart::CLASS, &data)).unwrap()
    else {
        panic!("not a TextPart");
    };
    assert_eq!(expected, transfer_encoding(&p));
    assert_eq!(
        original.body_to_string().unwrap(),
        p.body_to_string().unwrap()
    );
}

/// The `Content-Transfer-Encoding` of the prepared headers.
fn transfer_encoding(p: &TextPart) -> String {
    let headers = p.get_prepared_headers().unwrap();
    let encoding = headers.get("Content-Transfer-Encoding").unwrap();
    String::from_utf8(encoding.get_body_as_string().unwrap()).unwrap()
}

#[test]
fn testBinaryEncoding() {
    let body = b"raw\x00binary\x01payload".to_vec();
    let p = TextPart::new(body.clone(), None, "plain", Some("binary")).unwrap();

    assert_eq!(body, p.body_to_string().unwrap());
    assert_eq!(body, join(p.body_to_iterable().unwrap()));
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "text/plain", &[]),
            unstructured("Content-Transfer-Encoding", "binary"),
        ]),
        p.get_prepared_headers().unwrap()
    );
}

#[test]
fn testBinaryEncodingWithResourceContainingHighBytes() {
    let body = b"\xFF\xFE\x80\x00\x7F\xC3\xA9".to_vec();
    let f = Stream::memory(body.clone());
    f.rewind().unwrap();
    let p = TextPart::new(f.clone(), None, "plain", Some("binary")).unwrap();

    assert_eq!(body, p.body_to_string().unwrap());
    assert_eq!(body, join(p.body_to_iterable().unwrap()));
    f.close();
}

/// The prepared `Content-Type` header as a string.
fn content_type(p: &TextPart) -> String {
    let headers = p.get_prepared_headers().unwrap();
    let content_type = headers.get("Content-Type").unwrap();
    String::from_utf8(content_type.to_string().unwrap()).unwrap()
}

#[test]
fn testSetContentTypeParameter() {
    let mut p = TextPart::new("BEGIN:VCALENDAR", Some("utf-8"), "calendar", Some("8bit")).unwrap();
    p.set_content_type_parameter("method", "REQUEST")
        .unwrap()
        .set_content_type_parameter("component", "VEVENT")
        .unwrap();

    assert_eq!("calendar", p.get_media_subtype());
    assert_eq!(
        "Content-Type: text/calendar; method=REQUEST; component=VEVENT; charset=utf-8",
        content_type(&p)
    );
}

#[test]
fn testSetContentTypeParameterOverwritesAndSurvivesSerialization() {
    let mut p = TextPart::plain("content").unwrap();
    p.set_content_type_parameter("method", "PUBLISH").unwrap();
    p.set_content_type_parameter("method", "REQUEST").unwrap();

    let serialized = serialize_part(&mut Part::Text(p)).unwrap();
    let Some(Part::Text(n)) = unserialize_part(&serialized).unwrap() else {
        panic!("not a TextPart");
    };
    assert!(content_type(&n).contains("method=REQUEST"));
    assert!(!content_type(&n).contains("PUBLISH"));
}

#[test]
fn testFormDataBodyCannotEndBeforeEof() {
    let mut part = TextPart::plain(stalled_stream()).unwrap();
    part.set_disposition("form-data");

    assert_eq!(Class::Runtime, part.get_body().unwrap_err().class());
}

#[test]
fn testBodyReadFailsWhenRewindFails() {
    /// Can seek one time.
    struct FailedRewind(bool);
    impl Read for FailedRewind {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Ok(0)
        }
    }
    impl Seek for FailedRewind {
        fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
            if std::mem::take(&mut self.0) {
                Ok(7)
            } else {
                Err(io::Error::other("stream_seek() gives false"))
            }
        }
    }

    let part = TextPart::plain(Stream::seekable(FailedRewind(true))).unwrap();

    let error = part.get_body().unwrap_err();
    assert_eq!(Class::Runtime, error.class());
    assert_eq!("Unable to rewind the content stream.", error.message());
}

#[test]
fn testNonSeekableBodyReadFailureIsReported() {
    /// Fails one time, then is at its end.
    struct FailsOnce(bool);
    impl Read for FailsOnce {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            if std::mem::take(&mut self.0) {
                Err(io::Error::other("PSFS_ERR_FATAL"))
            } else {
                Ok(0)
            }
        }
    }

    let part = TextPart::plain(Stream::forward(FailsOnce(true))).unwrap();
    let messages = [0, 1].map(|_| part.get_body().unwrap_err().message().to_owned());

    assert_eq!(
        ["Unable to copy the message body stream."; 2],
        messages.each_ref().map(String::as_str)
    );
}

#[test]
fn testNonSeekableResourceCanBeReadSeveralTimes() {
    let body = "a".repeat(20_000).into_bytes();
    let part = || TextPart::new(pipe(body.clone()), Some("utf-8"), "plain", Some("8bit")).unwrap();

    let p = part();
    assert_eq!(body, p.get_body().unwrap());
    assert_eq!(body, p.body_to_string().unwrap());
    assert_eq!(body, join(p.body_to_iterable().unwrap()));

    let p = part();
    assert_eq!(body, join(p.body_to_iterable().unwrap()));
    assert_eq!(body, join(p.body_to_iterable().unwrap()));
    assert_eq!(body, p.get_body().unwrap());
}

#[rstest]
#[case::base64("base64")]
#[case::eight_bit("8bit")]
fn testStreamReadFailure(#[case] encoding: &str) {
    let part = TextPart::new(failing_stream(), None, "plain", Some(encoding)).unwrap();

    let error = part.body_to_iterable().unwrap_err();
    assert_eq!(Class::Runtime, error.class());
}

#[test]
fn testSerializationFailsWhenTheBodyCannotBeRead() {
    let part = TextPart::plain(failing_stream()).unwrap();

    let error = serialize_part(&mut Part::Text(part)).unwrap_err();
    assert_eq!(Class::Runtime, error.class());
}
