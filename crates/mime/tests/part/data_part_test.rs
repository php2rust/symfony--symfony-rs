//! DataPartTest.php at symfony/mime v8.2.3. testConstructorWithNonStringOrResource
//! is `n/a` (Rust's types refuse a `stdClass` body); testFromPathWithUrl
//! is `n/a` (a `File` is a local path: no `http://` stream wrapper). The
//! `serialize()` tests use `php2rs_rustfony_mime::serialization`.
//!
//! Upstream: symfony/mime Tests/Part/DataPartTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, base64};
use php2rs_rustfony_mime::Class;
use php2rs_rustfony_mime::header::{Header, IdentificationHeader};
use php2rs_rustfony_mime::part::{DataPart, Part};
use php2rs_rustfony_mime::serialization::{
    serialize_part, serialize_part_data, serialize_payload, unserialize_part,
};
use php2rs_rustfony_mime::stream::Stream;

use super::{headers, join, parameterized, unstructured};
use crate::common::{fixture, fixtures, gadget, new_headers, std_class};

fn part(body: &str, filename: Option<&str>, content_type: Option<&str>) -> DataPart {
    DataPart::new(body, filename.map(str::as_bytes), content_type, None).unwrap()
}

fn base64(bytes: &[u8]) -> Vec<u8> {
    base64::encode(bytes).into_bytes()
}

#[test]
fn testConstructor() {
    let p = part("content", None, None);
    assert_eq!(b"content".to_vec(), p.get_body().unwrap());
    assert_eq!(base64(b"content"), p.body_to_string().unwrap());
    assert_eq!(base64(b"content"), join(p.body_to_iterable().unwrap()));
    // bodyToIterable() can be called several times
    assert_eq!(base64(b"content"), join(p.body_to_iterable().unwrap()));
    assert_eq!("application", p.get_media_type());
    assert_eq!("octet-stream", p.get_media_subtype());

    let p = part("content", None, Some("text/html"));
    assert_eq!("text", p.get_media_type());
    assert_eq!("html", p.get_media_subtype());
}

#[test]
fn testConstructorWithResource() {
    let f = Stream::memory("content");
    f.rewind().unwrap();
    let p = DataPart::new(f.clone(), None, None, None).unwrap();
    assert_eq!(b"content".to_vec(), p.get_body().unwrap());
    assert_eq!(base64(b"content"), p.body_to_string().unwrap());
    assert_eq!(base64(b"content"), join(p.body_to_iterable().unwrap()));
    f.close();
}

#[test]
fn testHeaders() {
    let p = part("content", None, None);
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "application/octet-stream", &[]),
            unstructured("Content-Transfer-Encoding", "base64"),
            parameterized("Content-Disposition", "attachment", &[]),
        ]),
        p.get_prepared_headers().unwrap()
    );

    let p = part("content", Some("photo.jpg"), Some("text/html"));
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "text/html", &[("name", "photo.jpg")]),
            unstructured("Content-Transfer-Encoding", "base64"),
            parameterized(
                "Content-Disposition",
                "attachment",
                &[("name", "photo.jpg"), ("filename", "photo.jpg")]
            ),
        ]),
        p.get_prepared_headers().unwrap()
    );
}

#[test]
fn testAsInline() {
    let mut p = part("content", Some("photo.jpg"), Some("text/html"));
    p.as_inline();
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "text/html", &[("name", "photo.jpg")]),
            unstructured("Content-Transfer-Encoding", "base64"),
            parameterized(
                "Content-Disposition",
                "inline",
                &[("name", "photo.jpg"), ("filename", "photo.jpg")]
            ),
        ]),
        p.get_prepared_headers().unwrap()
    );
}

#[test]
fn testAsInlineWithCID() {
    let mut p = part("content", Some("photo.jpg"), Some("text/html"));
    p.as_inline();
    let cid = p.get_content_id().unwrap();
    let id: Header = IdentificationHeader::new("Content-ID", [cid])
        .unwrap()
        .into();
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "text/html", &[("name", "photo.jpg")]),
            unstructured("Content-Transfer-Encoding", "base64"),
            parameterized(
                "Content-Disposition",
                "inline",
                &[("name", "photo.jpg"), ("filename", "photo.jpg")]
            ),
            id,
        ]),
        p.get_prepared_headers().unwrap()
    );
}

#[test]
fn testFromPath() {
    let file = fixture("mimetypes/test.gif");
    let p = DataPart::from_path(&file, None, None).unwrap();
    let content = std::fs::read(String::from_utf8(file).unwrap()).unwrap();
    assert_eq!(content, p.get_body().unwrap());
    assert_eq!(base64(&content), p.body_to_string().unwrap());
    assert_eq!(base64(&content), join(p.body_to_iterable().unwrap()));
    assert_eq!("image", p.get_media_type());
    assert_eq!("gif", p.get_media_subtype());
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "image/gif", &[("name", "test.gif")]),
            unstructured("Content-Transfer-Encoding", "base64"),
            parameterized(
                "Content-Disposition",
                "attachment",
                &[("name", "test.gif"), ("filename", "test.gif")]
            ),
        ]),
        p.get_prepared_headers().unwrap()
    );
}

#[test]
fn testFromPathWithMeta() {
    let file = fixture("mimetypes/test.gif");
    let p = DataPart::from_path(&file, Some(b"photo.gif"), Some("image/jpeg")).unwrap();
    let content = std::fs::read(String::from_utf8(file).unwrap()).unwrap();
    assert_eq!(content, p.get_body().unwrap());
    assert_eq!(base64(&content), p.body_to_string().unwrap());
    assert_eq!(base64(&content), join(p.body_to_iterable().unwrap()));
    assert_eq!("image", p.get_media_type());
    assert_eq!("jpeg", p.get_media_subtype());
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "image/jpeg", &[("name", "photo.gif")]),
            unstructured("Content-Transfer-Encoding", "base64"),
            parameterized(
                "Content-Disposition",
                "attachment",
                &[("name", "photo.gif"), ("filename", "photo.gif")]
            ),
        ]),
        p.get_prepared_headers().unwrap()
    );
}

#[test]
fn testFromPathWithNotAFile() {
    let error = DataPart::from_path(format!("{}/mimetypes/", fixtures()), None, None).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\InvalidArgumentException"));
}

#[test]
fn testHasContentId() {
    let p = part("content", None, None);
    assert!(!p.has_content_id());
    p.get_content_id().unwrap();
    assert!(p.has_content_id());
}

#[test]
fn testSetContentId() {
    let mut p = part("content", None, None);
    p.set_content_id("test@test").unwrap();
    assert!(p.has_content_id());
    assert_eq!("test@test", p.get_content_id().unwrap());
}

#[test]
fn testSetContentIdInvalid() {
    let mut p = part("content", None, None);
    let error = p.set_content_id("test").map(drop).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\InvalidArgumentException"));
}

#[test]
fn testGetFilename() {
    let p = part("content", None, None);
    assert!(p.get_filename().is_none());

    let p = part("content", Some("filename"), None);
    assert_eq!(Some(&b"filename"[..]), p.get_filename());
}

#[test]
fn testGetContentType() {
    let p = part("content", None, None);
    assert_eq!("application/octet-stream", p.get_content_type());

    let p = part("content", None, Some("application/pdf"));
    assert_eq!("application/pdf", p.get_content_type());
}

#[test]
fn testSerialize() {
    let mut p = DataPart::new(Stream::memory("Text content"), None, None, None).unwrap();
    p.get_headers_mut().add_text_header("foo", "bar").unwrap();
    let expected = p.clone();
    let n = unserialize_part(&serialize_part(&mut p.into()).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(expected.to_string().unwrap(), n.to_string().unwrap());
}

#[test]
fn testSerializePreservesContentId() {
    let mut p = part("content", Some("image.jpg"), Some("image/jpeg"));
    p.as_inline();
    let cid = p.get_content_id().unwrap();

    let unserialized = unserialize_part(&serialize_part(&mut p.into()).unwrap())
        .unwrap()
        .unwrap();
    let Part::Data(unserialized) = unserialized else {
        panic!("not a DataPart");
    };

    assert!(unserialized.has_content_id());
    assert_eq!(cid, unserialized.get_content_id().unwrap());
}

#[test]
fn testUnserializeNativePayloadWithContentId() {
    let class = DataPart::CLASS;
    let mut parent = PhpArray::new();
    parent.insert("body", Value::from("content"));
    parent.insert("charset", Value::Null);
    parent.insert("subtype", Value::from("pdf"));
    parent.insert("disposition", Value::from("attachment"));
    parent.insert("name", Value::from("file.pdf"));
    parent.insert("encoding", Value::from("base64"));
    let mut data = PhpArray::new();
    data.insert("\0*\0_headers", new_headers());
    data.insert("\0*\0_parent", Value::Array(parent));
    data.insert(format!("\0{class}\0filename"), Value::from("file.pdf"));
    data.insert(format!("\0{class}\0mediaType"), Value::from("application"));
    data.insert(format!("\0{class}\0cid"), Value::from("foo@example.com"));

    let part = unserialize_part(&serialize_payload(class, &data))
        .unwrap()
        .unwrap();

    let mut expected = part_of("content", "file.pdf", "application/pdf");
    expected.set_content_id("foo@example.com").unwrap();
    assert_eq!(
        String::from_utf8(expected.to_string().unwrap()).unwrap(),
        String::from_utf8(part.to_string().unwrap()).unwrap()
    );
}

fn part_of(body: &str, filename: &str, content_type: &str) -> DataPart {
    part(body, Some(filename), Some(content_type))
}

/// `(new DataPart('content'))->__serialize()`.
fn template() -> PhpArray {
    serialize_part_data(&mut DataPart::new("content", None, None, None).unwrap().into()).unwrap()
}

/// `provideTrampolineKeys()`.
const TRAMPOLINE_KEYS: [&str; 3] = ["filename", "mediaType", "cid"];

#[test]
fn testUnserializeRejectsObjectInTypedStringProperty() {
    for key in TRAMPOLINE_KEYS {
        let mut template = template();
        template.insert(key, gadget("DataPartTestToStringGadget"));
        let e = unserialize_part(&serialize_payload(DataPart::CLASS, &template)).unwrap_err();
        assert_eq!(Class::BadMethodCall, e.class(), "{key}");
    }
}

#[test]
fn testUnserializeRejectsNonStringValue() {
    let mut values = Vec::new();
    for key in TRAMPOLINE_KEYS {
        values.push((format!("{key} int"), key, Value::Int(123)));
        values.push((format!("{key} object"), key, std_class()));
    }
    values.push(("mediaType null".to_owned(), "mediaType", Value::Null));
    for (name, key, value) in values {
        let mut template = template();
        template.insert(key, value);
        let e = unserialize_part(&serialize_payload(DataPart::CLASS, &template)).unwrap_err();
        assert_eq!(Class::BadMethodCall, e.class(), "{name}");
    }
}

#[test]
fn testExplicitZeroFilename() {
    let part =
        |name| DataPart::from_path(fixture("content.txt"), name, Some("text/plain")).unwrap();
    let p = part(Some(&b"0"[..]));

    assert_eq!(Some(&b"0"[..]), p.get_filename());
    assert_eq!(
        Some(b"0".to_vec()),
        p.get_prepared_headers()
            .unwrap()
            .get_header_parameter("Content-Disposition", "filename")
            .unwrap()
    );
    assert_eq!(
        Some(&b"content.txt"[..]),
        part(Some(&b""[..])).get_filename()
    );
    assert_eq!(Some(&b"content.txt"[..]), part(None).get_filename());
}

#[test]
fn testFromPathWithEncoding() {
    let file = fixture("mimetypes/test.gif");
    let p = DataPart::from_path_with_encoding(&file, None, None, Some("8bit")).unwrap();
    let content = std::fs::read(String::from_utf8(file).unwrap()).unwrap();
    assert_eq!(content, p.body_to_string().unwrap());
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "image/gif", &[("name", "test.gif")]),
            unstructured("Content-Transfer-Encoding", "8bit"),
            parameterized(
                "Content-Disposition",
                "attachment",
                &[("name", "test.gif"), ("filename", "test.gif")]
            ),
        ]),
        p.get_prepared_headers().unwrap()
    );
}

#[test]
fn testFromPathWithInvalidEncoding() {
    let error =
        DataPart::from_path_with_encoding(fixture("mimetypes/test.gif"), None, None, Some("foo"))
            .unwrap_err();
    assert_eq!(Class::InvalidArgument, error.class());
    assert!(error.message().contains("(\"foo\" given)"), "{error}");
}

#[test]
fn testBinaryEncodingPreservesRawBytes() {
    let body = b"\xFF\xFE\x80\x00\x7F\xC3\xA9raw\x01payload".to_vec();
    let p = DataPart::new(
        body.clone(),
        Some(b"blob.bin"),
        Some("application/octet-stream"),
        Some("binary"),
    )
    .unwrap();

    assert_eq!(body, p.body_to_string().unwrap());
    assert_eq!(body, join(p.body_to_iterable().unwrap()));
    assert_eq!(
        headers(vec![
            parameterized(
                "Content-Type",
                "application/octet-stream",
                &[("name", "blob.bin")]
            ),
            unstructured("Content-Transfer-Encoding", "binary"),
            parameterized(
                "Content-Disposition",
                "attachment",
                &[("name", "blob.bin"), ("filename", "blob.bin")]
            ),
        ]),
        p.get_prepared_headers().unwrap()
    );
}
