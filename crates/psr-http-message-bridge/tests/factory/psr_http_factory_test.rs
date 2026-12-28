//! Port of `Tests/Factory/PsrHttpFactoryTest.php`.
//!
//! The three factories of `provideFactories()` are the same in Rust: the
//! discovered factory is nyholm's `Psr17Factory`.
//!
//! Upstream: symfony/psr-http-message-bridge Tests/Factory/PsrHttpFactoryTest.php

use std::sync::Arc;

use nyholm_psr7::Psr17Factory;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_psr_http_message_bridge::{HttpMessageFactoryInterface, PsrHttpFactory};
use psr_http_message::{
    MessageInterface, RequestInterface, ResponseInterface, ServerRequestInterface,
    UploadedFileEntry, UploadedFiles,
};
use rstest::rstest;
use symfony_http_foundation::binary_file_response::{self, FileArgument};
use symfony_http_foundation::cookie::{Cookie, Expire, Options};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::php::{UPLOAD_ERR_NO_FILE, UPLOAD_ERR_OK};
use symfony_http_foundation::request::{Content, Parameters, Request};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};
use symfony_http_foundation::uploaded_file::UploadedFile;

use crate::support::{TempFile, array, at, nested, strings, text};

fn build_http_message_factory() -> PsrHttpFactory {
    PsrHttpFactory::with_factories(
        Psr17Factory,
        Arc::new(Psr17Factory),
        Arc::new(Psr17Factory),
        Psr17Factory,
    )
}

fn create_uploaded_file(
    file: &TempFile,
    original_name: &str,
    mime_type: &str,
    error: i64,
) -> Value {
    Value::Object(Arc::new(
        UploadedFile::new(
            file.path(),
            original_name,
            Some(PhpString::from(mime_type)),
            Some(error),
            true,
        )
        .unwrap(),
    ))
}

fn request(server: PhpArray, content: &str) -> Request {
    Request::new(Parameters {
        server,
        content: Content::String(PhpString::from(content)),
        ..Parameters::default()
    })
    .unwrap()
}

/// The uploaded file at `path` of the tree, as `(stream, name, media
/// type, error)`.
fn uploaded(
    files: &UploadedFiles,
    path: &[&str],
) -> Option<(String, Option<PhpString>, Option<PhpString>, i64)> {
    let (first, rest) = path.split_first()?;
    let (_, entry) = files.iter().find(|(key, _)| *key == Key::from(*first))?;
    match entry {
        UploadedFileEntry::File(file) if rest.is_empty() => Some((
            file.get_stream().map_or_else(
                |_| String::new(),
                |s| s.to_php_string().unwrap().to_string(),
            ),
            file.get_client_filename(),
            file.get_client_media_type(),
            file.get_error(),
        )),
        UploadedFileEntry::Nested(nested) => uploaded(nested, rest),
        UploadedFileEntry::File(_) => None,
    }
}

#[rstest]
#[case::discovery(PsrHttpFactory::new())]
#[case::incomplete_dependencies(PsrHttpFactory::with_factories(
    Psr17Factory,
    Arc::new(Psr17Factory),
    Arc::new(Psr17Factory),
    Psr17Factory
))]
#[case::nyholm(build_http_message_factory())]
fn test_create_request(#[case] factory: PsrHttpFactory) {
    let std_class = StdClass::object(PhpArray::new());
    let f1 = TempFile::new("sftest", "F1");
    let f2 = TempFile::new("sftest", "F2");
    let mut request = Request::new(Parameters {
        query: array(vec![
            ("bar", Value::Array(strings(&[("baz", "42")]))),
            ("foo", Value::from("1")),
        ]),
        request: array(vec![
            (
                "twitter",
                Value::Array(strings(&[
                    ("@dunglas", "Kévin Dunglas"),
                    ("@coopTilleuls", "Les-Tilleuls.coop"),
                ])),
            ),
            ("baz", Value::from("2")),
        ]),
        attributes: array(vec![
            ("a1", std_class.clone()),
            ("a2", Value::Array(strings(&[("foo", "bar")]))),
        ]),
        cookies: array(vec![
            ("c1", Value::from("foo")),
            ("c2", Value::Array(strings(&[("c3", "bar")]))),
        ]),
        files: array(vec![
            (
                "f1",
                create_uploaded_file(&f1, "f1.txt", "text/plain", UPLOAD_ERR_OK),
            ),
            (
                "foo",
                Value::Array(array(vec![(
                    "f2",
                    create_uploaded_file(&f2, "f2.txt", "text/plain", UPLOAD_ERR_OK),
                )])),
            ),
        ]),
        server: strings(&[
            ("REQUEST_METHOD", "POST"),
            ("HTTP_HOST", "dunglas.fr"),
            ("HTTP_X_SYMFONY", "2.8"),
            ("REQUEST_URI", "/testCreateRequest?bar[baz]=42&foo=1"),
            ("QUERY_STRING", "bar[baz]=42&foo=1"),
        ]),
        content: Content::String(PhpString::from("Content")),
    })
    .unwrap();
    request
        .headers_mut()
        .set(b" X-Broken", "abc", true)
        .unwrap();

    let psr_request = factory.create_request(&mut request).unwrap();

    let query_params = psr_request.get_query_params();
    let parsed_body = match psr_request.get_parsed_body() {
        Value::Array(body) => body,
        _ => PhpArray::new(),
    };
    let attributes = psr_request.get_attributes();
    let cookies = psr_request.get_cookie_params();
    let uploaded_files = psr_request.get_uploaded_files();
    let server_params = psr_request.get_server_params();
    let target = php2rs_compatibility_tools::value::url::urldecode(
        psr_request.get_request_target().as_bytes(),
    );
    let same_std_class = match (at(&attributes, "a1"), &std_class) {
        (Some(Value::Object(a)), Value::Object(b)) => Arc::ptr_eq(a, b),
        _ => false,
    };
    assert_eq!(
        (
            "Content".to_owned(),
            text("1"),
            text("42"),
            "/testCreateRequest?bar[baz]=42&foo=1".to_owned(),
            text("Kévin Dunglas"),
            text("Les-Tilleuls.coop"),
            text("2"),
            true,
            text("bar"),
            text("foo"),
            text("bar"),
        ),
        (
            psr_request.get_body().to_php_string().unwrap().to_string(),
            at(&query_params, "foo").cloned(),
            nested(at(&query_params, "bar"), "baz").cloned(),
            String::from_utf8_lossy(&target).into_owned(),
            nested(at(&parsed_body, "twitter"), "@dunglas").cloned(),
            nested(at(&parsed_body, "twitter"), "@coopTilleuls").cloned(),
            at(&parsed_body, "baz").cloned(),
            same_std_class,
            nested(at(&attributes, "a2"), "foo").cloned(),
            at(&cookies, "c1").cloned(),
            nested(at(&cookies, "c2"), "c3").cloned(),
        )
    );
    assert_eq!(
        (
            Some((
                "F1".to_owned(),
                Some("f1.txt".into()),
                Some("text/plain".into()),
                UPLOAD_ERR_OK
            )),
            Some((
                "F2".to_owned(),
                Some("f2.txt".into()),
                Some("text/plain".into()),
                UPLOAD_ERR_OK
            )),
            text("POST"),
            text("2.8"),
            PhpString::from("POST"),
            vec![PhpString::from("2.8")],
        ),
        (
            uploaded(&uploaded_files, &["f1"]),
            uploaded(&uploaded_files, &["foo", "f2"]),
            at(&server_params, "REQUEST_METHOD").cloned(),
            at(&server_params, "HTTP_X_SYMFONY").cloned(),
            psr_request.get_method(),
            psr_request.get_header(b"X-Symfony"),
        )
    );
}

#[rstest]
#[case::discovery(PsrHttpFactory::new())]
#[case::incomplete_dependencies(PsrHttpFactory::with_factories(
    Psr17Factory,
    Arc::new(Psr17Factory),
    Arc::new(Psr17Factory),
    Psr17Factory
))]
#[case::nyholm(build_http_message_factory())]
fn test_create_request_with_protocol_version(#[case] factory: PsrHttpFactory) {
    let mut request = request(
        strings(&[("HTTP_HOST", "dunglas.fr"), ("SERVER_PROTOCOL", "HTTP/2.0")]),
        "",
    );

    assert_eq!(
        PhpString::from("2.0"),
        factory
            .create_request(&mut request)
            .unwrap()
            .get_protocol_version()
    );
}

#[test]
fn test_create_request_keeps_the_hash_of_the_query_string_in_the_query_of_the_uri() {
    // PHP doesn't stop at the "#" when it parses the query string
    let mut request = Request::new(Parameters {
        query: strings(&[("id", "2")]),
        server: strings(&[
            ("HTTP_HOST", "dunglas.fr"),
            ("REQUEST_URI", "/path?id=1#&id=2"),
            ("QUERY_STRING", "id=1#&id=2"),
        ]),
        ..Parameters::default()
    })
    .unwrap();

    let psr_request = build_http_message_factory()
        .create_request(&mut request)
        .unwrap();

    assert_eq!(
        (
            PhpString::from("id=1%23&id=2"),
            PhpString::from(""),
            strings(&[("id", "2")])
        ),
        (
            psr_request.get_uri().get_query(),
            psr_request.get_uri().get_fragment(),
            psr_request.get_query_params()
        )
    );
}

#[test]
fn test_get_content_can_be_called_after_request_creation() {
    let mut request = request(strings(&[("HTTP_HOST", "dunglas.fr")]), "Content");

    let psr_request = build_http_message_factory()
        .create_request(&mut request)
        .unwrap();

    let content = match request.get_content(false).unwrap() {
        symfony_http_foundation::request::ContentValue::String(content) => content.to_string(),
        symfony_http_foundation::request::ContentValue::Resource(_) => String::new(),
    };
    assert_eq!(
        ("Content".to_owned(), "Content".to_owned()),
        (
            psr_request.get_body().to_php_string().unwrap().to_string(),
            content
        )
    );
}

#[rstest]
#[case::discovery(PsrHttpFactory::new())]
#[case::incomplete_dependencies(PsrHttpFactory::with_factories(
    Psr17Factory,
    Arc::new(Psr17Factory),
    Arc::new(Psr17Factory),
    Psr17Factory
))]
#[case::nyholm(build_http_message_factory())]
fn test_create_response(#[case] factory: PsrHttpFactory) {
    let mut response = Response::new(
        Some("Response content."),
        202,
        ResponseHeaderBag::new([
            ("X-Symfony", vec!["3.4"]),
            (" X-Broken-Header", vec!["abc"]),
        ])
        .unwrap(),
    )
    .unwrap();
    response.headers_mut().set_cookie(
        Cookie::new(
            "city",
            Options {
                value: Some("Lille".into()),
                expire: Expire::Timestamp(1_610_576_581),
                path: Some("/".into()),
                domain: None,
                secure: Some(false),
                http_only: true,
                raw: false,
                same_site: Some("lax".into()),
                partitioned: false,
            },
        )
        .unwrap(),
    );

    let psr_response = factory.create_response(&mut response).unwrap();

    let cookie_header = psr_response.get_header(b"Set-Cookie");
    let cookie = cookie_header
        .first()
        .map_or_else(String::new, ToString::to_string);
    let cookie_matches = cookie_matches(&cookie);
    assert_eq!(
        (
            "Response content.".to_owned(),
            202,
            vec![PhpString::from("3.4")],
            false,
            false,
            1,
            true
        ),
        (
            psr_response.get_body().to_php_string().unwrap().to_string(),
            psr_response.get_status_code(),
            psr_response.get_header(b"x-symfony"),
            psr_response.has_header(b" X-Broken-Header"),
            psr_response.has_header(b"X-Broken-Header"),
            cookie_header.len(),
            cookie_matches
        )
    );
}

#[test]
fn test_create_response_from_streamed() {
    let mut response = streamed_response::new(
        CallbackOrChunks::Callback(Arc::new(|| {
            streamed_response::echo("Line 1\n");
            streamed_response::flush();

            streamed_response::echo("Line 2\n");
            streamed_response::flush();
            Ok(())
        })),
        200,
        ResponseHeaderBag::new(Vec::<(&str, &str)>::new()).unwrap(),
    )
    .unwrap();

    let psr_response = build_http_message_factory()
        .create_response(&mut response)
        .unwrap();

    assert_eq!(
        "Line 1\nLine 2\n",
        psr_response.get_body().to_php_string().unwrap().to_string()
    );
}

#[test]
fn test_create_response_from_binary_file() {
    let file = TempFile::new("sftest", "Binary");
    let mut response = binary_file_response::new(
        FileArgument::Path(file.path()),
        200,
        Vec::<(&str, &str)>::new(),
        true,
        None,
        false,
        false,
    )
    .unwrap();

    let psr_response = build_http_message_factory()
        .create_response(&mut response)
        .unwrap();

    assert_eq!(
        "Binary",
        psr_response.get_body().to_php_string().unwrap().to_string()
    );
}

#[test]
fn test_create_response_from_binary_file_with_range() {
    let file = TempFile::new("sftest", "Binary");
    let mut request = Request::new(Parameters::default()).unwrap();
    request
        .headers_mut()
        .set(b"Range", "bytes=1-4", true)
        .unwrap();
    let mut response = binary_file_response::new(
        FileArgument::Path(file.path()),
        200,
        [("Content-Type", "plain/text")],
        true,
        None,
        false,
        false,
    )
    .unwrap();
    response.prepare(&mut request).unwrap();

    let psr_response = build_http_message_factory()
        .create_response(&mut response)
        .unwrap();

    assert_eq!(
        ("inar".to_owned(), PhpString::from("bytes 1-4/6")),
        (
            psr_response.get_body().to_php_string().unwrap().to_string(),
            psr_response.get_header_line(b"Content-Range")
        )
    );
}

#[test]
fn test_upload_err_no_file() {
    let this_file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/factory/psr_http_factory_test.rs"
    );
    let file = UploadedFile::new(this_file, "", None, Some(UPLOAD_ERR_NO_FILE), true).unwrap();
    let mut f2 = PhpArray::new();
    f2.insert("name", Value::Null);
    f2.insert("type", Value::Null);
    f2.insert("tmp_name", Value::Null);
    f2.insert("error", Value::Int(UPLOAD_ERR_NO_FILE));
    f2.insert("size", Value::Int(0));
    let mut request = Request::new(Parameters {
        files: array(vec![
            ("f1", Value::Object(Arc::new(file))),
            ("f2", Value::Array(f2)),
        ]),
        server: strings(&[
            ("REQUEST_METHOD", "POST"),
            ("HTTP_HOST", "dunglas.fr"),
            ("HTTP_X_SYMFONY", "2.8"),
        ]),
        content: Content::String(PhpString::from("Content")),
        ..Parameters::default()
    })
    .unwrap();

    let psr_request = build_http_message_factory()
        .create_request(&mut request)
        .unwrap();

    let uploaded_files = psr_request.get_uploaded_files();
    assert_eq!(
        (Some(UPLOAD_ERR_NO_FILE), Some(UPLOAD_ERR_NO_FILE)),
        (
            uploaded(&uploaded_files, &["f1"]).map(|f| f.3),
            uploaded(&uploaded_files, &["f2"]).map(|f| f.3)
        )
    );
}

#[rstest]
#[case::json_content(
    "{\"city\":\"Paris\",\"country\":\"France\"}",
    Value::Array(strings(&[("city", "Paris"), ("country", "France")]))
)]
#[case::empty_json_content("{}", Value::Array(PhpArray::new()))]
#[case::wrong_json_content("{\"city\":\"Paris\"", Value::Null)]
fn test_json_content(#[case] content: &str, #[case] expected: Value) {
    let mut request = request(
        strings(&[
            ("HTTP_HOST", "http_host.fr"),
            ("CONTENT_TYPE", "application/json"),
        ]),
        content,
    );

    let psr_request = build_http_message_factory()
        .create_request(&mut request)
        .unwrap();

    assert_eq!(expected, psr_request.get_parsed_body());
}

/// Checks the cookie like the upstream pattern
/// `{city=Lille; expires=Wed, 13.Jan.2021 22:23:01 GMT;( max-age=\d+;)? path=/; httponly}i`.
fn cookie_matches(cookie: &str) -> bool {
    let cookie = cookie.to_ascii_lowercase();
    let head = "city=lille; expires=wed, 13";
    let date = "jan";
    let time = "2021 22:23:01 gmt;";
    let tail = " path=/; httponly";
    cookie.match_indices(head).any(|(start, _)| {
        let rest = &cookie[start + head.len()..];
        let Some(rest) = rest.get(1..).filter(|r| r.starts_with(date)) else {
            return false;
        };
        let Some(rest) = rest.get(date.len() + 1..).filter(|r| r.starts_with(time)) else {
            return false;
        };
        let rest = &rest[time.len()..];
        let rest = rest
            .strip_prefix(" max-age=")
            .and_then(|r| {
                let digits = r.bytes().take_while(u8::is_ascii_digit).count();
                (digits > 0)
                    .then(|| &r[digits..])
                    .and_then(|r| r.strip_prefix(';'))
            })
            .unwrap_or(rest);
        rest.starts_with(tail)
    })
}
