//! Port of `Tests/Functional/CovertTest.php`: converts a request or a
//! response back and forth to make sure no data is lost.
//!
//! `assertEquals()` of each getter is a comparison of the getters' values,
//! listed in upstream's order with their names. Upstream's
//! `assertEquals($strToLower(...getHeaders()), ...)` compares two
//! generators, which `assertEquals()` finds equal whatever they yield (a
//! `Generator` has no properties to compare, as PHP shows): the headers are
//! not compared here either.
//!
//! Upstream: symfony/psr-http-message-bridge Tests/Functional/CovertTest.php

use std::sync::Arc;

use nyholm_psr7::{Psr17Factory, Response as Psr7Response, ServerRequest as Psr7Request};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_psr_http_message_bridge::{
    HttpFoundationFactory, HttpFoundationFactoryInterface, HttpMessageFactoryInterface,
    PsrHttpFactory,
};
use psr_http_factory::UriArg;
use psr_http_message::{
    MessageInterface, ResponseInterface, ServerRequestInterface, UploadedFileEntry, UploadedFiles,
};
use rstest::rstest;
use symfony_http_foundation::cookie::{Cookie, Expire, Options};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::php::UPLOAD_ERR_OK;
use symfony_http_foundation::request::{Content, ContentValue, Parameters, Request};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::uploaded_file::UploadedFile;

use crate::support::{TempFile, array, strings};

/// `new PsrHttpFactory($nyholmFactory, $nyholmFactory, $nyholmFactory,
/// $nyholmFactory)`.
fn psr17_factory() -> PsrHttpFactory {
    PsrHttpFactory::with_factories(
        Psr17Factory,
        Arc::new(Psr17Factory),
        Arc::new(Psr17Factory),
        Psr17Factory,
    )
}

/// `createUploadedFile()`.
fn create_uploaded_file(content: &str, original_name: &str, mime_type: &str, error: i64) -> Value {
    let file = TempFile::new("sftest", content);
    let path = file.path();
    std::mem::forget(file);
    Value::Object(Arc::new(
        UploadedFile::new(
            path,
            original_name,
            Some(PhpString::from(mime_type)),
            Some(error),
            true,
        )
        .unwrap(),
    ))
}

/// The first request of `requestProvider()`.
fn sf_request() -> Request {
    let mut query = strings(&[("foo", "1")]);
    query.insert("bar", Value::Array(strings(&[("baz", "42")])));
    let mut request = PhpArray::new();
    request.insert(
        "twitter",
        Value::Array(strings(&[
            ("@dunglas", "Kévin Dunglas"),
            ("@coopTilleuls", "Les-Tilleuls.coop"),
        ])),
    );
    request.insert("baz", Value::from("2"));
    let attributes = array(vec![("a2", Value::Array(strings(&[("foo", "bar")])))]);
    let cookies = array(vec![
        ("c1", Value::from("foo")),
        ("c2", Value::Array(strings(&[("c3", "bar")]))),
    ]);
    let files = array(vec![
        (
            "f1",
            create_uploaded_file("F1", "f1.txt", "text/plain", UPLOAD_ERR_OK),
        ),
        (
            "foo",
            Value::Array(array(vec![(
                "f2",
                create_uploaded_file("F2", "f2.txt", "text/plain", UPLOAD_ERR_OK),
            )])),
        ),
    ]);
    let mut server = strings(&[
        ("REQUEST_METHOD", "POST"),
        ("HTTP_HOST", "dunglas.fr"),
        ("SERVER_NAME", "dunglas.fr"),
    ]);
    server.insert("SERVER_PORT", Value::Null);
    for (key, value) in [
        ("HTTP_X_SYMFONY", "2.8"),
        ("REQUEST_URI", "/testCreateRequest?foo=1&bar%5Bbaz%5D=42"),
        ("QUERY_STRING", "foo=1&bar%5Bbaz%5D=42"),
        ("SERVER_PROTOCOL", "HTTP/2.0"),
    ] {
        server.insert(key, Value::from(value));
    }

    Request::new(Parameters {
        query,
        request,
        attributes,
        cookies,
        files,
        server,
        content: Content::String("Content".into()),
    })
    .unwrap()
}

fn psr7_request(method: &str, uri: &str) -> Psr7Request {
    Psr7Request::create(method.as_bytes(), UriArg::String(uri.into())).unwrap()
}

/// A request of `requestProvider()`, with the factories that convert it.
enum RequestCase {
    /// `[$sfRequest, $psr17Factory, $symfonyFactory]`.
    Symfony,
    /// `[$psr7Request, $symfonyFactory, $psr17Factory]`.
    Psr7(fn() -> Psr7Request),
}

/// What `testConvertRequestMultipleTimes` compares of an `HttpFoundation`
/// request.
fn symfony_request_getters(request: &mut Request) -> Vec<(&'static str, String)> {
    let content = match request.get_content(false).unwrap() {
        ContentValue::String(content) => content.to_string(),
        ContentValue::Resource(_) => String::new(),
    };
    vec![
        ("getBasePath", format!("{:?}", request.get_base_path())),
        ("getBaseUrl", format!("{:?}", request.get_base_url())),
        ("getContent", content),
        ("getEncodings", format!("{:?}", request.get_encodings())),
        ("getETags", format!("{:?}", request.get_etags())),
        ("getHost", format!("{:?}", request.get_host())),
        ("getHttpHost", format!("{:?}", request.get_http_host())),
        ("getMethod", format!("{:?}", request.get_method())),
        ("getPassword", format!("{:?}", request.get_password())),
        ("getPathInfo", format!("{:?}", request.get_path_info())),
        ("getPort", format!("{:?}", request.get_port())),
        (
            "getProtocolVersion",
            format!("{:?}", request.get_protocol_version()),
        ),
        (
            "getQueryString",
            format!("{:?}", request.get_query_string()),
        ),
        ("getRequestUri", format!("{:?}", request.get_request_uri())),
        ("getScheme", format!("{:?}", request.get_scheme())),
        (
            "getSchemeAndHttpHost",
            format!("{:?}", request.get_scheme_and_http_host()),
        ),
        ("getScriptName", format!("{:?}", request.get_script_name())),
        ("getUri", format!("{:?}", request.get_uri())),
        ("getUser", format!("{:?}", request.get_user())),
        ("getUserInfo", format!("{:?}", request.get_user_info())),
    ]
}

/// `getUploadedFiles()` by what `assertEquals()` compares of an uploaded
/// file.
fn uploaded_files(files: UploadedFiles) -> Vec<(Key, String)> {
    files
        .into_iter()
        .map(|(key, entry)| {
            let entry = match entry {
                UploadedFileEntry::File(file) => format!(
                    "{:?} {} {:?} {:?} {:?}",
                    file.get_stream().map(|s| s.to_php_string()).ok(),
                    file.get_error(),
                    file.get_size(),
                    file.get_client_filename(),
                    file.get_client_media_type()
                ),
                UploadedFileEntry::Nested(nested) => format!("{:?}", uploaded_files(nested)),
            };
            (key, entry)
        })
        .collect()
}

/// `(array) $request->getParsedBody()`.
fn parsed_body_array(body: Value) -> PhpArray {
    match body {
        Value::Array(body) => body,
        Value::Object(object) => object.properties(),
        _ => PhpArray::new(),
    }
}

/// What `testConvertRequestMultipleTimes` compares of a PSR-7 request.
fn psr_request_getters(request: &dyn ServerRequestInterface) -> Vec<(&'static str, String)> {
    vec![
        ("getAttributes", format!("{:?}", request.get_attributes())),
        (
            "getCookieParams",
            format!("{:?}", request.get_cookie_params()),
        ),
        (
            "getParsedBody",
            format!("{:?}", parsed_body_array(request.get_parsed_body())),
        ),
        (
            "getQueryParams",
            format!("{:?}", request.get_query_params()),
        ),
        (
            "getUploadedFiles",
            format!("{:?}", uploaded_files(request.get_uploaded_files())),
        ),
        ("getMethod", format!("{:?}", request.get_method())),
        (
            "getRequestTarget",
            format!("{:?}", request.get_request_target()),
        ),
        ("getUri", request.get_uri().to_php_string().to_string()),
        (
            "getBody",
            request.get_body().to_php_string().unwrap().to_string(),
        ),
        (
            "getProtocolVersion",
            format!("{:?}", request.get_protocol_version()),
        ),
    ]
}

#[rstest]
#[case::symfony_request(RequestCase::Symfony)]
#[case::post_with_query_params(RequestCase::Psr7(|| {
    psr7_request("POST", "http://tnyholm.se/foo/?bar=biz")
        .with_query_params(strings(&[("bar", "biz")]))
}))]
#[case::https(RequestCase::Psr7(|| psr7_request("GET", "https://hey-octave.com/")))]
#[case::http2(RequestCase::Psr7(|| {
    psr7_request("GET", "https://hey-octave.com/").with_protocol_version(b"2.0").unwrap()
}))]
#[case::https_port_443(RequestCase::Psr7(|| psr7_request("GET", "https://hey-octave.com:443/")))]
#[case::https_port_4242(RequestCase::Psr7(|| psr7_request("GET", "https://hey-octave.com:4242/")))]
#[case::http_port_80(RequestCase::Psr7(|| psr7_request("GET", "http://hey-octave.com:80/")))]
fn convert_request_multiple_times(#[case] request: RequestCase) {
    let symfony_factory = HttpFoundationFactory::default();
    match request {
        RequestCase::Symfony => {
            let mut request = sf_request();
            let temporary_request = psr17_factory().create_request(&mut request).unwrap();
            let mut final_request = symfony_factory
                .create_request(&temporary_request, false)
                .unwrap();

            assert_eq!(
                symfony_request_getters(&mut request),
                symfony_request_getters(&mut final_request)
            );
        }
        RequestCase::Psr7(request) => {
            let request = request();
            let mut temporary_request = symfony_factory.create_request(&request, false).unwrap();
            let final_request = psr17_factory()
                .create_request(&mut temporary_request)
                .unwrap();

            assert_eq!(
                psr_request_getters(&request),
                psr_request_getters(&final_request)
            );
        }
    }
}

/// A response of `responseProvider()`, with the factories that convert
/// it.
enum ResponseCase {
    /// `[$sfResponse, $psr17Factory, $symfonyFactory]`.
    Symfony,
    /// `[$zendResponse, $symfonyFactory, $psr17Factory]`.
    Psr7,
}

/// The first response of `responseProvider()`.
fn sf_response() -> Response {
    let mut response = Response::new(
        Some(PhpString::from("Response content.")),
        202,
        ResponseHeaderBag::new([("x-symfony", "3.4")]).unwrap(),
    )
    .unwrap();
    // Cookie::create('city', 'Lille', new \DateTime('Wed, 13 Jan 2021 22:23:01 GMT'))
    response.headers_mut().set_cookie(
        Cookie::new(
            "city",
            Options {
                value: Some("Lille".into()),
                expire: Expire::Timestamp(1_610_576_581),
                path: Some("/".into()),
                domain: None,
                secure: None,
                http_only: true,
                raw: false,
                same_site: Some("lax".into()),
                partitioned: false,
            },
        )
        .unwrap(),
    );
    response
}

/// What `testConvertResponseMultipleTimes` compares of an
/// `HttpFoundation` response.
fn symfony_response_getters(response: &Response) -> Vec<(&'static str, String)> {
    vec![
        ("getAge", format!("{:?}", response.get_age())),
        ("getCharset", format!("{:?}", response.get_charset())),
        ("getContent", format!("{:?}", response.get_content())),
        ("getDate", format!("{:?}", response.get_date())),
        ("getEtag", format!("{:?}", response.get_etag())),
        ("getExpires", format!("{:?}", response.get_expires())),
        (
            "getLastModified",
            format!("{:?}", response.get_last_modified()),
        ),
        ("getMaxAge", format!("{:?}", response.get_max_age())),
        (
            "getProtocolVersion",
            format!("{:?}", response.get_protocol_version()),
        ),
        ("getStatusCode", format!("{:?}", response.get_status_code())),
        ("getTtl", format!("{:?}", response.get_ttl())),
    ]
}

/// What `testConvertResponseMultipleTimes` compares of a PSR-7 response.
fn psr_response_getters(response: &dyn ResponseInterface) -> Vec<(&'static str, String)> {
    vec![
        ("getStatusCode", format!("{:?}", response.get_status_code())),
        (
            "getReasonPhrase",
            format!("{:?}", response.get_reason_phrase()),
        ),
        (
            "getBody",
            response.get_body().to_php_string().unwrap().to_string(),
        ),
        (
            "getProtocolVersion",
            format!("{:?}", response.get_protocol_version()),
        ),
    ]
}

#[rstest]
#[case::symfony_response(ResponseCase::Symfony)]
#[case::psr7_response(ResponseCase::Psr7)]
fn convert_response_multiple_times(#[case] response: ResponseCase) {
    let symfony_factory = HttpFoundationFactory::default();
    match response {
        ResponseCase::Symfony => {
            let mut response = sf_response();
            let temporary_response = psr17_factory().create_response(&mut response).unwrap();
            let final_response = symfony_factory
                .create_response(&temporary_response, false)
                .unwrap();

            assert_eq!(
                symfony_response_getters(&response),
                symfony_response_getters(&final_response)
            );
        }
        ResponseCase::Psr7 => {
            let headers = array(vec![(
                "location",
                Value::Array(PhpArray::from_iter([(
                    Key::from(0),
                    Value::from("http://example.com/"),
                )])),
            )]);
            let zend_response = Psr7Response::new(302, &headers, None, b"1.1", None).unwrap();
            let mut temporary_response = symfony_factory
                .create_response(&zend_response, false)
                .unwrap();
            let final_response = psr17_factory()
                .create_response(&mut temporary_response)
                .unwrap();

            assert_eq!(
                psr_response_getters(&zend_response),
                psr_response_getters(&final_response)
            );
        }
    }
}
