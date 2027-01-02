//! RequestFunctionalTest.php and ResponseFunctionalTest.php at
//! symfony/http-foundation v8.2.3, through the PHP-FPM emulation
//! (`sapi`) in place of PHP's built-in server: each request is what the
//! test's `file_get_contents()` sends, its fixture script is written in
//! Rust from `Tests/Fixtures/{request,response}-functional/`, and what the
//! test reads is the body the SAPI sends. Names and assertions are
//! PHPUnit's; a data provider's sets run in one test.
//!
//! `testCookie` reads each fixture's `.expected` file from `upstream/`
//! (skipped with a note when it is not fetched); each fixture is a case.
//! `deleted_cookie` runs http-kernel's `SessionListener` over a native
//! session (a dev-dependency), and the formats' `%s` and `%d` are
//! PHPUnit's.
//!
//! Upstream: symfony/http-foundation Tests/RequestFunctionalTest.php Tests/ResponseFunctionalTest.php
#![allow(
    clippy::too_many_lines,
    reason = "test code ports PHPUnit tests and helpers as they are"
)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use php2rs_rustfony_http_foundation::cookie::{Cookie, Options};
use php2rs_rustfony_http_foundation::file_bag::uploaded_file;
use php2rs_rustfony_http_foundation::header_bag::ResponseHeaderBag;
use php2rs_rustfony_http_foundation::json_response::JsonResponse;
use php2rs_rustfony_http_foundation::php::{
    Globals, set_globals, take_globals, with_globals, with_output,
};
use php2rs_rustfony_http_foundation::php_session;
use php2rs_rustfony_http_foundation::request::Request;
use php2rs_rustfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use php2rs_rustfony_http_foundation::request_stack_object::RequestStackObject;
use php2rs_rustfony_http_foundation::response::Response;
use php2rs_rustfony_http_foundation::sapi::{self, CgiRequest, Ini, Sapi, SetCookie};
use php2rs_rustfony_http_foundation::session::session_factory::SessionFactory;
use php2rs_rustfony_http_foundation::session::storage::native_session_storage_factory::NativeSessionStorageFactory;
use php2rs_rustfony_http_foundation::session_object::{SESSION_FACTORY, SessionFactoryObject};
use rstest::rstest;
use symfony_dependency_injection::container::Container;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::{RequestEvent, ResponseEvent};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::session_listener::SessionListener;

use crate::native_session::SavePath;

fn param(name: &str, value: &str) -> (PhpString, PhpString) {
    (PhpString::from(name), PhpString::from(value))
}

/// What PHP's built-in server passes for the test's request.
fn request(method: &str, content_type: &str, body: &[u8]) -> CgiRequest {
    let length = body.len().to_string();
    CgiRequest {
        environment: Vec::new(),
        params: vec![
            param("DOCUMENT_ROOT", "/fixtures/request-functional"),
            param("REMOTE_ADDR", "127.0.0.1"),
            param("SERVER_PROTOCOL", "HTTP/1.1"),
            param("SERVER_NAME", "localhost"),
            param("SERVER_PORT", "8054"),
            param("REQUEST_URI", "/"),
            param("REQUEST_METHOD", method),
            param("SCRIPT_NAME", "/index.php"),
            param("SCRIPT_FILENAME", "/fixtures/request-functional/index.php"),
            param("HTTP_HOST", "localhost:8054"),
            param("HTTP_CONTENT_TYPE", content_type),
            param("HTTP_CONTENT_LENGTH", &length),
            param("CONTENT_TYPE", content_type),
            param("CONTENT_LENGTH", &length),
        ],
        stdin: body.to_vec(),
        time: 0.0,
    }
}

fn upload_dir() -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("http-foundation-functional-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `Fixtures/request-functional/index.php`: `createFromGlobals()`, then
/// a `JsonResponse` of the request's fields and files, sent.
fn request_functional(cgi: &CgiRequest) -> serde_json::Value {
    let ini = Ini {
        upload_tmp_dir: upload_dir(),
        ..Ini::default()
    };
    let started = sapi::start(cgi, &ini).unwrap();
    set_globals(started.globals);
    let request = Request::create_from_globals().unwrap();
    let mut files = PhpArray::new();
    for (key, value) in request.files().all().iter() {
        let file = uploaded_file(value).unwrap();
        let mut entry = PhpArray::new();
        entry.insert(
            "clientOriginalName",
            Value::String(file.get_client_original_name().clone()),
        );
        entry.insert(
            "clientMimeType",
            Value::String(file.get_client_mime_type().clone()),
        );
        entry.insert(
            "content",
            Value::String(PhpString::from(file.get_content().unwrap())),
        );
        files.insert(key.clone(), Value::Array(entry));
    }
    let mut data = PhpArray::new();
    data.insert("request", Value::Array(request.request().all().clone()));
    data.insert("files", Value::Array(files));
    let mut response =
        JsonResponse::new(Value::Array(data), 200, Vec::<(&str, &str)>::new(), false).unwrap();
    response.send(true).unwrap();
    let mut out = Sapi::new(&ini, false);
    for call in with_output(|o| o.calls.clone()) {
        out.apply(&call);
    }
    let body = out.end().body;
    take_globals();
    sapi::finish(&started.uploaded);
    serde_json::from_slice(&body).unwrap()
}

fn provideMethodsRequiringExplicitBodyParsing() -> Vec<&'static str> {
    // PHP's built-in server doesn't support QUERY
    vec!["PUT", "DELETE", "PATCH"]
}

#[test]
fn testFormUrlEncodedBodyParsing() {
    for method in provideMethodsRequiringExplicitBodyParsing() {
        let response = request_functional(&request(
            method,
            "application/x-www-form-urlencoded",
            b"foo=bar",
        ));

        assert_eq!(
            serde_json::json!({"foo": "bar"}),
            response["request"],
            "{method}"
        );
    }
}

#[test]
fn testMultipartFormDataBodyParsing() {
    for method in provideMethodsRequiringExplicitBodyParsing() {
        let body = b"--boundary\r\n\
                     Content-Disposition: form-data; name=foo\r\n\
                     \r\n\
                     bar\r\n\
                     --boundary\r\n\
                     Content-Disposition: form-data; name=baz; filename=baz.txt\r\n\
                     Content-Type: text/plain\r\n\
                     \r\n\
                     qux\r\n\
                     --boundary--";
        let data = request_functional(&request(
            method,
            "multipart/form-data; boundary=boundary",
            body,
        ));

        assert_eq!(
            serde_json::json!({"foo": "bar"}),
            data["request"],
            "{method}"
        );
        assert_eq!(
            serde_json::json!({"baz": {
                "clientOriginalName": "baz.txt",
                "clientMimeType": "text/plain",
                "content": "qux",
            }}),
            data["files"],
            "{method}"
        );
    }
}

/// `print_r()` of a list of strings.
fn print_r(list: &[PhpString]) -> Vec<u8> {
    let mut out = b"Array\n(\n".to_vec();
    for (i, line) in list.iter().enumerate() {
        out.extend_from_slice(format!("    [{i}] => ").as_bytes());
        out.extend_from_slice(line.as_bytes());
        out.push(b'\n');
    }
    out.extend_from_slice(b")\n");
    out
}

/// One response-functional fixture: `common.inc`, the fixture's body, then
/// the shutdown function; the body PHP sends.
fn response_fixture(fixture: &str) -> Vec<u8> {
    set_globals(Globals::default());
    let ini = Ini {
        x_powered_by: Some(PhpString::from("PHP/8.4.27")),
        ..Ini::default()
    };
    let mut sapi = Sapi::new(&ini, false);
    // common.inc
    sapi.header_remove(Some(b"X-Powered-By"));
    sapi.header(b"Content-Type: text/plain; charset=utf-8", true, 0);
    sapi.ob_start();
    let mut r = Response::new(
        Some(""),
        200,
        ResponseHeaderBag::new(Vec::<(&str, &str)>::new()).unwrap(),
    )
    .unwrap();
    r.headers_mut()
        .set(b"Date", "Sat, 12 Nov 1955 20:04:00 GMT", true)
        .unwrap();

    let str1 = "=,; \t\r\n\x0b\x0c";
    let str2 = "?*():@&+$/%#[]";
    let cookie = |name: &str,
                  value: &str,
                  path: &str,
                  http_only: bool,
                  raw: bool,
                  same_site: Option<&str>| {
        Cookie::new(
            name,
            Options {
                value: Some(PhpString::from(value)),
                expire: 0.into(),
                path: Some(PhpString::from(path)),
                domain: None,
                secure: Some(false),
                http_only,
                raw,
                same_site: same_site.map(PhpString::from),
                partitioned: false,
            },
        )
    };
    let mut after_send: Vec<(SetCookie, bool)> = Vec::new();
    match fixture {
        "cookie_urlencode" => {
            r.headers_mut()
                .set_cookie(cookie(str1, str1, "", false, false, None).unwrap());
            r.headers_mut()
                .set_cookie(cookie(str2, str2, "", false, false, None).unwrap());
            r.send_headers(None).unwrap();
            after_send.push((
                SetCookie {
                    name: PhpString::from(str2),
                    value: PhpString::from(str2),
                    path: PhpString::from("/"),
                    ..SetCookie::default()
                },
                false,
            ));
        }
        "cookie_raw_urlencode" => {
            r.headers_mut()
                .set_cookie(cookie(str2, str2, "/", false, true, None).unwrap());
            r.send_headers(None).unwrap();
            after_send.push((
                SetCookie {
                    name: PhpString::from(str2),
                    value: PhpString::from(str2),
                    path: PhpString::from("/"),
                    ..SetCookie::default()
                },
                true,
            ));
        }
        "cookie_samesite_lax" => {
            r.headers_mut().set_cookie(
                cookie(
                    "CookieSamesiteLaxTest",
                    "LaxValue",
                    "/",
                    true,
                    false,
                    Some("lax"),
                )
                .unwrap(),
            );
            r.send_headers(None).unwrap();
        }
        "cookie_samesite_strict" => {
            r.headers_mut().set_cookie(
                cookie(
                    "CookieSamesiteStrictTest",
                    "StrictValue",
                    "/",
                    true,
                    false,
                    Some("strict"),
                )
                .unwrap(),
            );
            r.send_headers(None).unwrap();
        }
        "invalid_cookie_name" => {
            match Cookie::new(
                "Hello + world",
                Options {
                    value: Some(PhpString::from("hodor")),
                    path: None,
                    secure: None,
                    http_only: false,
                    raw: true,
                    ..Options::default()
                },
            ) {
                Ok(c) => r.headers_mut().set_cookie(c),
                Err(e) => sapi.echo(e.message().as_bytes()),
            }
        }
        "deleted_cookie" => deleted_cookie(r),
        other => panic!("no fixture {other}"),
    }
    for call in with_output(|o| std::mem::take(&mut o.calls)) {
        sapi.apply(&call);
    }
    for (cookie, raw) in after_send {
        sapi.setcookie(&cookie, raw).unwrap();
    }
    // register_shutdown_function()
    sapi.echo(b"\n");
    let _ = php_session::session_write_close();
    for call in with_output(|o| std::mem::take(&mut o.calls)) {
        sapi.apply(&call);
    }
    let list = sapi.headers_list();
    sapi.echo(&print_r(&list));
    sapi.echo(b"shutdown\n");
    take_globals();
    sapi.end().body
}

/// `deleted_cookie.php`: a session started through `SessionListener`
/// with the fixture's session id, then invalidated; the listener clears
/// its cookie on the response.
fn deleted_cookie(r: Response) {
    let _save_path = SavePath::set_up();
    let session_id = "vqd4dpbtst3af0k4sdl18nebkn";
    php_session::set_session_id(session_id);
    let session_name = php_session::session_name();
    with_globals(|g| {
        g.cookie
            .insert(session_name.clone(), Value::string(session_id));
    });

    let request: RequestHandle = Handle::new(Request::default());
    request.with_mut(|r| {
        r.cookies_mut()
            .set(
                session_name.to_string_lossy().as_ref(),
                Value::string(session_id),
            )
            .unwrap();
    });

    let request_stack = RequestStack::new([]);
    request_stack.push(request.clone());

    let session_factory = SessionFactory::new(
        request_stack.clone(),
        Arc::new(NativeSessionStorageFactory::new(
            PhpArray::new(),
            None,
            None,
            false,
        )),
        None,
        None,
    );

    let container = Container::new(None);
    container
        .set(
            "request_stack",
            Some(RequestStackObject::value(request_stack)),
        )
        .unwrap();
    container
        .set(
            "session_factory",
            Some(SessionFactoryObject::value(
                SESSION_FACTORY,
                Arc::new(session_factory),
            )),
        )
        .unwrap();

    let listener = SessionListener::new(Some(container), false, PhpArray::new());

    let kernel: Arc<dyn HttpKernelInterface> = Arc::new(FixtureKernel);
    let response: ResponseHandle = Handle::new(r);
    listener.on_kernel_request(&RequestEvent::new(
        kernel.clone(),
        request.clone(),
        Some(MAIN_REQUEST),
    ));
    let session = request.with_mut(Request::get_session).unwrap();
    session.set("foo", Value::string("bar")).unwrap();
    session.invalidate(None).unwrap();

    let mut event = ResponseEvent::new(kernel, request, MAIN_REQUEST, response.clone(), None);
    listener.on_kernel_response(&mut event).unwrap();

    response
        .with_mut(|r| r.send_headers(None).map(|_| ()))
        .unwrap();
}

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

/// The fixture's anonymous kernel; the listener does not call it.
struct FixtureKernel;

impl HttpKernelInterface for FixtureKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        unreachable!("the listener does not call the kernel")
    }
}

/// `assertStringMatchesFormatFile()` for formats without placeholders
/// other than `%%`.
fn matches_format(format: &[u8], actual: &[u8]) -> bool {
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < format.len() {
        match (format[at], format.get(at + 1)) {
            (b'%', Some(b'%')) => {
                tokens.push(Token::Byte(b'%'));
                at += 2;
            }
            (b'%', Some(b's')) => {
                tokens.push(Token::Line);
                at += 2;
            }
            (b'%', Some(b'd')) => {
                tokens.push(Token::Digits);
                at += 2;
            }
            (b'%', Some(b)) if b"eSaAwixfc".contains(b) => {
                panic!("a format placeholder this port does not read");
            }
            // any other `%` is itself
            (byte, _) => {
                tokens.push(Token::Byte(byte));
                at += 1;
            }
        }
    }
    // PHPUnit compares with the trailing newlines of both trimmed.
    let trim = |s: &[u8]| {
        s.iter()
            .rposition(|b| !matches!(b, b'\n' | b'\r'))
            .map_or(0, |e| e + 1)
    };
    let end = tokens
        .iter()
        .rposition(|t| !matches!(t, Token::Byte(b'\n' | b'\r')))
        .map_or(0, |e| e + 1);
    matches_tokens(&tokens[..end], &actual[..trim(actual)])
}

/// A piece of an `assertStringMatchesFormat()` format.
#[derive(Clone, Copy)]
enum Token {
    /// The byte itself.
    Byte(u8),
    /// `%s`: one or more bytes up to the end of the line.
    Line,
    /// `%d`: one or more digits.
    Digits,
}

/// Whether the whole of `actual` matches the tokens (backtracking, as
/// PHPUnit's regular expression does).
fn matches_tokens(tokens: &[Token], actual: &[u8]) -> bool {
    let Some((first, rest)) = tokens.split_first() else {
        return actual.is_empty();
    };
    match *first {
        Token::Byte(byte) => actual.first() == Some(&byte) && matches_tokens(rest, &actual[1..]),
        Token::Line | Token::Digits => {
            let fits = |b: &u8| match first {
                Token::Digits => b.is_ascii_digit(),
                _ => !matches!(b, b'\n' | b'\r'),
            };
            let longest = actual.iter().take_while(|b| fits(b)).count();
            (1..=longest)
                .rev()
                .any(|len| matches_tokens(rest, &actual[len..]))
        }
    }
}

/// `ResponseFunctionalTest::testCookie`: every `cookie` fixture of
/// `provideCookie()`, as a case.
#[rstest]
#[case::cookie_raw_urlencode("cookie_raw_urlencode")]
#[case::cookie_samesite_lax("cookie_samesite_lax")]
#[case::cookie_samesite_strict("cookie_samesite_strict")]
#[case::cookie_urlencode("cookie_urlencode")]
#[case::deleted_cookie("deleted_cookie")]
#[case::invalid_cookie_name("invalid_cookie_name")]
fn testCookie(#[case] fixture: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/http-foundation/Tests/Fixtures/response-functional");
    if !dir.is_dir() {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return;
    }
    let result = expires_with_spaces(&response_fixture(fixture));
    let expected = std::fs::read(dir.join(format!("{fixture}.expected"))).unwrap();
    assert!(
        matches_format(&expected, &result),
        "{fixture}:\n{}",
        String::from_utf8_lossy(&result)
    );
}

/// `preg_replace_callback('/expires=[^;]++/', fn ($m) => str_replace('-',
/// ' ', $m[0]), $result)`.
fn expires_with_spaces(result: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(result.len());
    let mut at = 0;
    while at < result.len() {
        if result[at..].starts_with(b"expires=") {
            let end = result[at..]
                .iter()
                .position(|&b| b == b';')
                .map_or(result.len(), |end| at + end);
            out.extend(
                result[at..end]
                    .iter()
                    .map(|&b| if b == b'-' { b' ' } else { b }),
            );
            at = end;
        } else {
            out.push(result[at]);
            at += 1;
        }
    }
    out
}
