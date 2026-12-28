//! Port of Symfony\Component\ErrorHandler\Tests\ErrorRenderer\FileLinkFormatterTest.php.
//!
//! `testAfterUnserialize` and `testSerialize` are n/a: PHP serialization
//! of the object is not ported.
//!
//! Upstream: symfony/error-handler Tests/ErrorRenderer/FileLinkFormatterTest.php

use php2rs_compatibility_tools::value::{Handle, PhpString, Value};
use php2rs_rustfony_error_handler::FileLinkFormatter;
use php2rs_rustfony_error_handler::error_renderer::file_link_formatter::UrlFormat;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;

/// `__DIR__`.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");

#[test]
fn testWhenNoFileLinkFormatAndNoRequest() {
    let mut sut = FileLinkFormatter::from_parts(Vec::new());

    assert_eq!(
        None,
        sut.format(b"/kernel/root/src/my/very/best/file.php", 3)
    );
}

#[test]
fn testWhenFileLinkFormatAndNoRequest() {
    let file = format!("{DIR}/file.php");

    let mut sut = FileLinkFormatter::new(Some(b"debug://open?url=file://%f&line=%l")).with_request(
        Some(RequestStack::default()),
        None,
        None,
    );

    assert_eq!(
        Some(PhpString::from(
            format!("debug://open?url=file://{file}&line=3").as_str()
        )),
        sut.format(file.as_bytes(), 3)
    );
}

#[test]
fn testWhenNoFileLinkFormatAndRequest() {
    let file = format!("{DIR}/file.php");
    let request_stack = RequestStack::default();
    let mut request = Request::new(Parameters::default()).expect("request");

    request
        .server_mut()
        .set("SERVER_NAME", Value::from("www.example.org"));
    request.server_mut().set("SERVER_PORT", Value::Int(80));
    request
        .server_mut()
        .set("SCRIPT_NAME", Value::from("/index.php"));
    request
        .server_mut()
        .set("SCRIPT_FILENAME", Value::from("/public/index.php"));
    request
        .server_mut()
        .set("REQUEST_URI", Value::from("/index.php/example"));
    request_stack.push(Handle::new(request));

    let mut sut = FileLinkFormatter::from_parts(Vec::new()).with_request(
        Some(request_stack),
        Some(PhpString::from(DIR)),
        Some(UrlFormat::String(PhpString::from(
            "/_profiler/open?file=%f&line=%l#line%l",
        ))),
    );

    assert_eq!(
        Some(PhpString::from(
            "http://www.example.org/_profiler/open?file=file.php&line=3#line3"
        )),
        sut.format(file.as_bytes(), 3)
    );
}

#[test]
fn testIdeFileLinkFormat() {
    let file = format!("{DIR}/file.php");

    let mut sut = FileLinkFormatter::new(Some(b"atom"));

    assert_eq!(
        Some(PhpString::from(
            format!("atom://core/open/file?filename={file}&line=3").as_str()
        )),
        sut.format(file.as_bytes(), 3)
    );
}

/// `providePathMappings()`: guest and host directories.
const PATH_MAPPINGS: [&[(&str, &str)]; 2] = [
    // single path mapping
    &[("/var/www/app/", "/user/name/project/")],
    // multiple path mapping
    &[
        ("/var/www/app/", "/user/name/project/"),
        ("/var/www/app2/", "/user/name/project2/"),
    ],
];

#[test]
fn testIdeFileLinkFormatWithPathMappingParameters() {
    for mappings in PATH_MAPPINGS {
        let params = mappings.iter().fold(String::new(), |c, (guest, host)| {
            c + "&" + guest + ">" + host
        });
        let format = format!("vscode://file/%f:%l{params}");
        let mut sut = FileLinkFormatter::new(Some(format.as_bytes()));
        for (guest, host) in mappings {
            let file_guest = format!("{guest}file.php");
            let file_host = format!("{host}file.php");
            assert_eq!(
                Some(PhpString::from(
                    format!("vscode://file/{file_host}:3").as_str()
                )),
                sut.format(file_guest.as_bytes(), 3)
            );
        }
    }
}
