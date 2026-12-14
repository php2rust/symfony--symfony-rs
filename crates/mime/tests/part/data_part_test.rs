//! DataPartTest.php at symfony/mime v8.1.10. testConstructorWithNonStringOrResource
//! is `n/a` (Rust's types refuse a `stdClass` body); testFromPathWithUrl
//! is `n/a` (a `File` is a local path: no `http://` stream wrapper); the
//! `serialize()` tests wait for PHP serialization of parts.
//!
//! Upstream: symfony/mime Tests/Part/DataPartTest.php

use php_value::base64;
use symfony_mime::header::{Header, IdentificationHeader};
use symfony_mime::part::DataPart;
use symfony_mime::stream::Stream;

use super::{headers, join, parameterized, unstructured};
use crate::common::{fixture, fixtures};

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
