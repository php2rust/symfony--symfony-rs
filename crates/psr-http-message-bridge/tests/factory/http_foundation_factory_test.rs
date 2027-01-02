//! Port of `Tests/Factory/HttpFoundationFactoryTest.php`.
//!
//! The fixtures are the Rust ones of `tests/fixtures.rs`; what upstream
//! reads through reflection (`createUploadedFile()`) is public in Rust.
//! What a streamed response echoes is read from the recorded output in
//! place of `ob_start()`/`ob_get_clean()`.
//!
//! Upstream: symfony/psr-http-message-bridge Tests/Factory/HttpFoundationFactoryTest.php

use std::sync::Arc;
use std::{env, fs};

use nyholm_psr7::Psr17Factory;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_psr_http_message_bridge::{
    HttpFoundationFactory, HttpFoundationFactoryInterface,
};
use psr_http_factory::{
    ServerRequestFactoryInterface, StreamFactoryInterface, UploadedFileFactoryInterface, UriArg,
};
use psr_http_message::{ServerRequestInterface, UploadedFileEntry};
use rstest::rstest;
use symfony_http_foundation::cookie::SameSite;
use symfony_http_foundation::file_bag;
use symfony_http_foundation::header_bag::Cookies;
use symfony_http_foundation::php::{
    Globals, OutputCall, UPLOAD_ERR_CANT_WRITE, UPLOAD_ERR_EXTENSION, UPLOAD_ERR_FORM_SIZE,
    UPLOAD_ERR_INI_SIZE, UPLOAD_ERR_NO_FILE, UPLOAD_ERR_NO_TMP_DIR, UPLOAD_ERR_OK,
    UPLOAD_ERR_PARTIAL, set_globals, with_output,
};
use symfony_http_foundation::request::{ContentValue, Request};

use crate::fixtures::{Response, ServerRequest, Stream, UploadedFile, Uri};
use crate::support::{TempFile, at, nested, strings};

fn factory() -> HttpFoundationFactory {
    HttpFoundationFactory::default()
}

/// `createUploadedFile()`: the file is left on disk for the factory to
/// move.
fn create_uploaded_file(
    content: &str,
    error: i64,
    client_file_name: &str,
    client_media_type: &str,
) -> psr_http_message::UploadedFile {
    let file = TempFile::new("sftest", content);
    let path = file.path();
    std::mem::forget(file);
    let size = i64::try_from(content.len()).unwrap();
    Arc::new(UploadedFile::new(
        path,
        Some(size),
        error,
        client_file_name,
        client_media_type,
    ))
}

fn content(request: &mut Request) -> String {
    match request.get_content(false).unwrap() {
        ContentValue::String(content) => content.to_string(),
        ContentValue::Resource(_) => String::new(),
    }
}

fn client_original_name(value: Option<&Value>) -> String {
    value
        .and_then(file_bag::uploaded_file)
        .map_or_else(String::new, |file| {
            file.get_client_original_name().to_string()
        })
}

/// A request with the other constructor arguments at their defaults.
fn server_request(version: &str, headers: Vec<(&str, Vec<&str>)>, body: Stream) -> ServerRequest {
    ServerRequest::new(version, headers, body, "/", "GET", Uri::shared(""))
}

#[test]
fn test_create_request() {
    let std_class = StdClass::object(PhpArray::new());
    let mut server_request = ServerRequest::new(
        "1.1",
        vec![
            ("X-Dunglas-API-Platform", vec!["1.0"]),
            ("X-data", vec!["a", "b"]),
        ],
        Stream::new("The body"),
        "/about/kevin",
        "GET",
        Uri::shared("http://les-tilleuls.coop/about/kevin"),
    );
    server_request.server = strings(&[("country", "France")]);
    server_request.cookies = strings(&[("city", "Lille")]);
    server_request.query = strings(&[("url", "http://les-tilleuls.coop")]);
    server_request.uploaded_files = vec![
        (
            Key::from("doc1"),
            UploadedFileEntry::File(create_uploaded_file(
                "Doc 1",
                UPLOAD_ERR_OK,
                "doc1.txt",
                "text/plain",
            )),
        ),
        (
            Key::from("nested"),
            UploadedFileEntry::Nested(vec![(
                Key::from("docs"),
                UploadedFileEntry::Nested(vec![
                    (
                        Key::from(0),
                        UploadedFileEntry::File(create_uploaded_file(
                            "Doc 2",
                            UPLOAD_ERR_OK,
                            "doc2.txt",
                            "text/plain",
                        )),
                    ),
                    (
                        Key::from(1),
                        UploadedFileEntry::File(create_uploaded_file(
                            "Doc 3",
                            UPLOAD_ERR_OK,
                            "doc3.txt",
                            "text/plain",
                        )),
                    ),
                ]),
            )]),
        ),
    ];
    server_request.data = Value::Array(strings(&[("url", "http://dunglas.fr")]));
    let mut attributes = PhpArray::new();
    attributes.insert("custom", std_class.clone());
    server_request.attributes = attributes;

    let mut symfony_request = factory().create_request(&server_request, false).unwrap();
    let files = symfony_request.files().all().clone();
    let docs = nested(at(&files, "nested"), "docs");
    let doc = |index: i64| match docs {
        Some(Value::Array(docs)) => client_original_name(docs.get(&Key::from(index))),
        _ => String::new(),
    };

    assert_eq!(
        (
            Some(Value::from("http://les-tilleuls.coop")),
            "doc1.txt".to_owned(),
            "doc2.txt".to_owned(),
            "doc3.txt".to_owned(),
            Some(Value::from("http://dunglas.fr")),
            Some(std_class),
            Some(Value::from("Lille")),
            Some(Value::from("France")),
            "The body".to_owned(),
            Some(PhpString::from("1.0")),
            vec![Some(PhpString::from("a")), Some(PhpString::from("b"))],
        ),
        (
            at(symfony_request.query().all(), "url").cloned(),
            client_original_name(at(&files, "doc1")),
            doc(0),
            doc(1),
            at(symfony_request.request().all(), "url").cloned(),
            at(symfony_request.attributes().all(), "custom").cloned(),
            at(symfony_request.cookies().all(), "city").cloned(),
            at(symfony_request.server().all(), "country").cloned(),
            content(&mut symfony_request),
            symfony_request
                .headers()
                .get("X-Dunglas-API-Platform", None),
            symfony_request.headers().all_of("X-data"),
        )
    );
}

#[test]
fn test_create_request_with_query_params_not_in_sync_with_the_uri() {
    // e.g. query params parsed from a raw query string that the URI ends at the "#"
    let server_request = Psr17Factory
        .create_server_request(
            b"GET",
            UriArg::String("http://example.com/path?id=1#&id=2".into()),
            PhpArray::new(),
        )
        .unwrap()
        .with_query_params(strings(&[("id", "2")]));

    let mut symfony_request = factory().create_request(&server_request, false).unwrap();

    assert_eq!(
        (
            strings(&[("id", "2")]),
            Value::from("id=2"),
            PhpString::from("/path?id=2")
        ),
        (
            symfony_request.query().all().clone(),
            symfony_request.server().get("QUERY_STRING", Value::Null),
            symfony_request.get_request_uri().unwrap()
        )
    );
}

#[test]
fn test_create_request_keeps_the_query_string_of_the_uri_in_sync_with_query_params() {
    let mut query = strings(&[("b", "1"), ("a", "A")]);
    let mut c = PhpArray::new();
    c.push(Value::from("x y")).unwrap();
    query.insert("c", Value::Array(c));
    let server_request = Psr17Factory
        .create_server_request(
            b"GET",
            UriArg::String("http://example.com/path?b=1&a=%41&c%5B%5D=x+y".into()),
            PhpArray::new(),
        )
        .unwrap()
        .with_query_params(query);

    let mut symfony_request = factory().create_request(&server_request, false).unwrap();

    assert_eq!(
        (
            Value::from("b=1&a=%41&c%5B%5D=x+y"),
            PhpString::from("/path?b=1&a=%41&c%5B%5D=x+y")
        ),
        (
            symfony_request.server().get("QUERY_STRING", Value::Null),
            symfony_request.get_request_uri().unwrap()
        )
    );
}

#[test]
fn test_create_request_keeps_the_query_string_of_the_uri_without_query_params() {
    let server_request = ServerRequest::new(
        "1.1",
        vec![],
        Stream::default(),
        "/path?a=1",
        "GET",
        Uri::shared("http://example.com/path?a=1"),
    );

    let mut symfony_request = factory().create_request(&server_request, false).unwrap();

    assert_eq!(
        (Value::from("a=1"), PhpString::from("/path?a=1")),
        (
            symfony_request.server().get("QUERY_STRING", Value::Null),
            symfony_request.get_request_uri().unwrap()
        )
    );
}

#[test]
fn test_create_request_ignores_content_header_names_with_underscores_in_server_params() {
    let mut server_request = ServerRequest::new(
        "1.1",
        vec![
            ("Content-Type", vec!["text/plain"]),
            ("Content_Type", vec!["application/json"]),
            ("Content_Length", vec!["999"]),
        ],
        Stream::default(),
        "/",
        "POST",
        Uri::shared(""),
    );
    server_request.server = strings(&[
        ("CONTENT_TYPE", "application/json"),
        ("CONTENT_LENGTH", "999"),
    ]);

    let request = factory().create_request(&server_request, false).unwrap();

    assert_eq!(
        (Some("text/plain".into()), None, false, false),
        (
            request.headers().get("Content-Type", None),
            request.headers().get("Content-Length", None),
            request.server().has("CONTENT_TYPE"),
            request.server().has("CONTENT_LENGTH"),
        )
    );
}

#[rstest]
#[case::underscores_only(vec![("X_Forwarded_For", vec!["127.0.0.1"])], vec![], vec![])]
#[case::dash_and_underscores(
    vec![("X-Forwarded-For", vec!["203.0.113.9"]), ("X_Forwarded_For", vec!["127.0.0.1"])],
    vec!["203.0.113.9"],
    vec![]
)]
#[case::dash_and_mixed(
    vec![("X-Forwarded-For", vec!["203.0.113.9"]), ("x_forwarded-for", vec!["127.0.0.1"])],
    vec!["203.0.113.9"],
    vec![]
)]
#[case::underscores_in_server(
    vec![("X_Forwarded_For", vec!["127.0.0.1"])],
    vec![],
    vec![("HTTP_X_FORWARDED_FOR", "127.0.0.1")]
)]
#[case::dash_and_underscores_in_server(
    vec![("X-Forwarded-For", vec!["203.0.113.9"]), ("X_Forwarded_For", vec!["127.0.0.1"])],
    vec!["203.0.113.9"],
    vec![("HTTP_X_FORWARDED_FOR", "127.0.0.1")]
)]
fn create_request_ignores_header_names_with_underscores(
    #[case] headers: Vec<(&str, Vec<&str>)>,
    #[case] expected: Vec<&str>,
    #[case] server: Vec<(&str, &str)>,
) {
    let mut server_request = server_request("1.1", headers, Stream::default());
    server_request.server = strings(&server);

    let request = factory().create_request(&server_request, false).unwrap();

    assert_eq!(
        expected
            .into_iter()
            .map(|value| Some(PhpString::from(value)))
            .collect::<Vec<_>>(),
        request.headers().all_of("X-Forwarded-For")
    );
}

#[test]
fn test_create_request_with_streamed_body() {
    let server_request = server_request("1.1", vec![], Stream::new("The body"));

    let mut symfony_request = factory().create_request(&server_request, true).unwrap();

    let body = match symfony_request.get_content(false).unwrap() {
        ContentValue::String(content) => content.to_string(),
        ContentValue::Resource(_) => String::new(),
    };
    assert_eq!("The body", body);
}

#[test]
fn test_create_request_with_null_parsed_body() {
    let server_request = server_request("1.1", vec![], Stream::default());

    let request = factory().create_request(&server_request, false).unwrap();

    assert_eq!(0, request.request().all().len());
}

#[test]
fn test_create_request_with_object_parsed_body() {
    let mut server_request = server_request("1.1", vec![], Stream::default());
    server_request.data = StdClass::object(PhpArray::new());

    let request = factory().create_request(&server_request, false).unwrap();

    assert_eq!(0, request.request().all().len());
}

#[test]
fn test_create_request_with_uri() {
    let mut server_request = server_request("1.1", vec![], Stream::default());
    server_request.uri = Uri::shared("http://les-tilleuls.coop/about/kevin");

    let mut request = factory().create_request(&server_request, false).unwrap();

    assert_eq!(
        PhpString::from("/about/kevin"),
        request.get_path_info().unwrap()
    );
}

#[test]
fn test_create_request_with_protocol_version() {
    let mut server_request = server_request("2.0", vec![], Stream::default());
    server_request.server = strings(&[("SERVER_PROTOCOL", "HTTP/1.1")]);

    let request = factory().create_request(&server_request, false).unwrap();

    assert_eq!(
        Some(PhpString::from("HTTP/2.0")),
        request.get_protocol_version().unwrap()
    );
}

#[test]
fn test_create_uploaded_file() {
    let uploaded_file = create_uploaded_file(
        "An uploaded file.",
        UPLOAD_ERR_OK,
        "myfile.txt",
        "text/plain",
    );
    let symfony_uploaded_file = factory()
        .create_uploaded_file(Arc::clone(&uploaded_file))
        .unwrap();
    let size = symfony_uploaded_file.get_size().unwrap();

    let tmp_dir = env::temp_dir();
    let filename = format!("sf_psr-http-message-bridge_{}", std::process::id());
    symfony_uploaded_file
        .move_to(
            tmp_dir.to_string_lossy().as_bytes(),
            Some(filename.as_bytes()),
        )
        .unwrap();
    let moved = tmp_dir.join(&filename);
    let moved_content = fs::read_to_string(&moved).unwrap_or_default();
    let _ = fs::remove_file(&moved);

    assert_eq!(
        (
            uploaded_file.get_size(),
            UPLOAD_ERR_OK,
            PhpString::from("myfile.txt"),
            PhpString::from("txt"),
            PhpString::from("text/plain"),
            "An uploaded file.".to_owned(),
        ),
        (
            size,
            symfony_uploaded_file.get_error(),
            symfony_uploaded_file.get_client_original_name().clone(),
            symfony_uploaded_file.get_client_original_extension(),
            symfony_uploaded_file.get_client_mime_type().clone(),
            moved_content,
        )
    );
}

#[test]
fn test_create_request_removes_the_temporary_files_of_uploads() {
    let psr17_factory = Psr17Factory;
    let uploaded_file = psr17_factory
        .create_uploaded_file(
            psr17_factory.create_stream(b"An uploaded file.").unwrap(),
            Some(17),
            UPLOAD_ERR_OK,
            Some(b"myfile.txt"),
            Some(b"text/plain"),
        )
        .unwrap();
    let server_request = psr17_factory
        .create_server_request(
            b"POST",
            UriArg::String("http://localhost/".into()),
            PhpArray::new(),
        )
        .unwrap()
        .with_uploaded_files(vec![(
            Key::from("file"),
            UploadedFileEntry::File(uploaded_file),
        )])
        .unwrap();

    let request = factory().create_request(&server_request, false).unwrap();
    let path = file_bag::uploaded_file(&request.files().get("file", Value::Null))
        .unwrap()
        .get_pathname()
        .to_vec();
    let path = String::from_utf8(path).unwrap();

    assert_eq!("An uploaded file.", fs::read_to_string(&path).unwrap());

    drop(request);

    assert!(!fs::exists(&path).unwrap());
}

#[test]
fn test_create_uploaded_file_keeps_the_moved_file() {
    let uploaded_file = create_uploaded_file(
        "An uploaded file.",
        UPLOAD_ERR_OK,
        "myfile.txt",
        "text/plain",
    );
    let symfony_uploaded_file = factory().create_uploaded_file(uploaded_file).unwrap();
    let tmp_dir = env::temp_dir();
    let filename = format!("sf_psr-http-message-bridge_kept_{}", std::process::id());
    symfony_uploaded_file
        .move_to(
            tmp_dir.to_string_lossy().as_bytes(),
            Some(filename.as_bytes()),
        )
        .unwrap();

    drop(symfony_uploaded_file);

    let target = tmp_dir.join(&filename);
    assert_eq!("An uploaded file.", fs::read_to_string(&target).unwrap());
    fs::remove_file(target).unwrap();
}

#[test]
fn test_create_uploaded_file_with_error() {
    let uploaded_file = create_uploaded_file("Error.", UPLOAD_ERR_CANT_WRITE, "e", "text/plain");
    let symfony_uploaded_file = factory().create_uploaded_file(uploaded_file).unwrap();

    let error = symfony_uploaded_file
        .move_to(
            env::temp_dir().to_string_lossy().as_bytes(),
            Some(b"shouldFail.txt"),
        )
        .unwrap_err();

    assert_eq!(
        (
            UPLOAD_ERR_CANT_WRITE,
            true,
            "The file \"e\" could not be written on disk.".to_owned()
        ),
        (
            symfony_uploaded_file.get_error(),
            error.is_a("Symfony\\Component\\HttpFoundation\\File\\Exception\\FileException"),
            error.message().to_string()
        )
    );
}

#[rstest]
#[case::upload_err_ini_size(UPLOAD_ERR_INI_SIZE)]
#[case::upload_err_form_size(UPLOAD_ERR_FORM_SIZE)]
#[case::upload_err_partial(UPLOAD_ERR_PARTIAL)]
#[case::upload_err_no_file(UPLOAD_ERR_NO_FILE)]
#[case::upload_err_no_tmp_dir(UPLOAD_ERR_NO_TMP_DIR)]
#[case::upload_err_cant_write(UPLOAD_ERR_CANT_WRITE)]
#[case::upload_err_extension(UPLOAD_ERR_EXTENSION)]
fn create_uploaded_file_with_error_does_not_read_the_stream(#[case] error: i64) {
    let psr17_factory = Psr17Factory;
    let uploaded_file = psr17_factory
        .create_uploaded_file(
            psr17_factory.create_stream(b"").unwrap(),
            Some(0),
            error,
            Some(b"a.php"),
            Some(b"image/jpeg"),
        )
        .unwrap();

    let symfony_uploaded_file = factory().create_uploaded_file(uploaded_file).unwrap();

    assert_eq!(
        (error, false, PhpString::from("a.php")),
        (
            symfony_uploaded_file.get_error(),
            symfony_uploaded_file.is_valid(),
            symfony_uploaded_file.get_client_original_name().clone()
        )
    );
}

/// What was echoed, joined.
fn echoed() -> String {
    with_output(|o| {
        o.calls
            .iter()
            .filter_map(|call| match call {
                OutputCall::Echo(text) => Some(text.to_string()),
                _ => None,
            })
            .collect()
    })
}

#[test]
fn test_create_response() {
    let response = Response::new(
        "1.0",
        vec![
            ("X-Symfony", vec!["2.8"]),
            (
                "Set-Cookie",
                vec![
                    "theme=light",
                    "test",
                    "ABC=AeD; Domain=dunglas.fr; Path=/kevin; Expires=Wed, 13 Jan 2021 22:23:01 GMT; Secure; HttpOnly; SameSite=Strict",
                ],
            ),
        ],
        Stream::new("The response body"),
        200,
    );

    let symfony_response = factory().create_response(&response, false).unwrap();

    let Cookies::Flat(cookies) = symfony_response.headers().get_cookies("flat").unwrap() else {
        panic!("flat cookies");
    };
    let cookie = |i: usize| {
        let cookie = &cookies[i];
        (
            cookie.name().to_string(),
            cookie.value().map(ToString::to_string),
            cookie.expires_time(),
            cookie.domain().map(ToString::to_string),
            cookie.path().to_string(),
            cookie.is_secure(),
            cookie.is_http_only(),
        )
    };
    assert_eq!(
        (
            PhpString::from("1.0"),
            Some(PhpString::from("2.8")),
            (
                "theme".to_owned(),
                Some("light".to_owned()),
                0,
                None,
                "/".to_owned(),
                false,
                false
            ),
            ("test".to_owned(), None),
            (
                "ABC".to_owned(),
                Some("AeD".to_owned()),
                // strtotime('Wed, 13 Jan 2021 22:23:01 GMT')
                1_610_576_581,
                Some("dunglas.fr".to_owned()),
                "/kevin".to_owned(),
                true,
                true
            ),
            Some(SameSite::Strict),
            Some(PhpString::from("The response body")),
            200,
        ),
        (
            symfony_response.get_protocol_version().clone(),
            symfony_response.headers().get("X-Symfony", None),
            cookie(0),
            (cookie(1).0, cookie(1).1),
            cookie(2),
            cookies[2].same_site(),
            symfony_response.get_content().cloned(),
            symfony_response.get_status_code(),
        )
    );

    set_globals(Globals::default());
    let mut symfony_response = factory().create_response(&response, true).unwrap();
    symfony_response.send_content().unwrap();

    assert_eq!(
        ("The response body".to_owned(), 200),
        (echoed(), symfony_response.get_status_code())
    );
}
