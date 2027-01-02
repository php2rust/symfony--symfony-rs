//! HttpClientTraitTest.php at symfony/http-client
//! 020afd9d29ab335de99ba997346a900f8f983d5f. Names and assertions are
//! PHPUnit's; each data provider is a table, run case by case. The test
//! class uses the trait, so `__CLASS__` is the test class.
//!
//! `testNormalizeBodyMultipartForwardStream` (group `network`) downloads
//! a file with PHP's `http://` wrapper (`fopen()`, registered by
//! `plain_fopen::register()`) and with a client's `toStream()`; it skips,
//! with a note on stderr, when the host cannot be reached.
//!
//! Upstream: symfony/http-client Tests/HttpClientTraitTest.php

use std::fs;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use md5::Md5;
use php2rs_compatibility_tools::value::object::{EnumCase, StdClass};
use php2rs_compatibility_tools::value::stream::{self, WrapperOrOptions};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value, php_array};
use php2rs_rustfony_http_client::contracts::HttpClientInterface as _;
use php2rs_rustfony_http_client::http_client_trait::{
    BodyCallback, CHUNK_SIZE, get_proxy_url, normalize_body, normalize_headers,
    normalize_peer_fingerprint, parse_url, remove_dot_segments, resolve_url, set_env_var,
    set_server_var,
};
use php2rs_rustfony_http_client::internal::plain_fopen;
use php2rs_rustfony_http_client::response::stream_wrapper::StreamWrapper;
use php2rs_rustfony_http_client::{
    Exception, HttpClient, HttpClientTrait, MockHttpClient, MockResponse, ResponseFactory, UrlParts,
};
use rstest::rstest;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use symfony_http_client_contracts::options_defaults;

use crate::http_client_test_case::set_up;
use crate::php::{assoc, at, list, s, strings};

const RFC3986_BASE: &str = "http://a/b/c/d;p?q";

fn this() -> HttpClientTrait {
    HttpClientTrait::new("Symfony\\Component\\HttpClient\\Tests\\HttpClientTraitTest")
}

fn none() -> PhpArray {
    PhpArray::new()
}

fn parse(url: &str) -> UrlParts {
    parse_url(url.as_bytes(), &none(), None).unwrap()
}

/// `expectException(InvalidArgumentException::class)` and
/// `expectExceptionMessage($message)` (a substring).
fn assert_invalid_argument<T: std::fmt::Debug>(result: Result<T, Exception>, message: &str) {
    let error = result.unwrap_err();
    assert!(
        error.is_a("Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException"),
        "{error}"
    );
    assert!(
        error.message().to_string().contains(message),
        "{error} does not contain {message}"
    );
}

#[test]
fn testPrepareRequestUrl() {
    // providePrepareRequestUrl()
    let cases: Vec<(&str, &str, PhpArray)> = vec![
        ("http://example.com/", "http://example.com/", none()),
        ("http://example.com/?a=1&b=b", ".", none()),
        ("http://example.com/?a=2&b=b", ".?a=2", none()),
        (
            "http://example.com/?a=3&b=b",
            ".",
            assoc([("a", Value::Int(3))]),
        ),
        (
            "http://example.com/?a=3&b=b",
            ".?a=0",
            assoc([("a", Value::Int(3))]),
        ),
        (
            "http://example.com/",
            "http://example.com/",
            assoc([("a", Value::Null)]),
        ),
        (
            "http://example.com/?b=",
            "http://example.com/",
            assoc([("b", s(""))]),
        ),
        (
            "http://example.com/?b=",
            "http://example.com/",
            assoc([("a", Value::Null), ("b", s(""))]),
        ),
        (
            "http://example.com/?a=3&a=4&b=b",
            ".",
            php_array![php_array!["a" => 3], php_array!["a" => 4]],
        ),
        (
            "http://example.com/?c=3&c=4&a=1&b=b",
            ".?c=0",
            php_array![php_array!["c" => 3], php_array!["c" => 4]],
        ),
        (
            "http://example.com/?b=b",
            "http://example.com/?a=0&a=1&b=b",
            php_array![php_array!["a" => Value::Null]],
        ),
    ];
    for (expected, url, query) in cases {
        let defaults = assoc([
            ("base_uri", s("http://example.com?c=c")),
            (
                "query",
                Value::Array(assoc([("a", Value::Int(1)), ("b", s("b"))])),
            ),
        ]);
        let (_, defaults) = this()
            .prepare_request(None, None, defaults, &none(), false)
            .unwrap();

        let (url_parts, _) = this()
            .prepare_request(
                None,
                Some(url.as_bytes()),
                assoc([("query", Value::Array(query))]),
                &defaults,
                false,
            )
            .unwrap();
        assert_eq!(
            expected,
            String::from_utf8(url_parts.unwrap().implode()).unwrap(),
            "{url}"
        );
    }
}

#[test]
fn testPrepareRequestWithBodyIsArray() {
    let defaults = assoc([
        ("base_uri", s("http://example.com?c=c")),
        (
            "query",
            Value::Array(assoc([("a", Value::Int(1)), ("b", s("b"))])),
        ),
        ("body", Value::Array(none())),
    ]);
    let (_, defaults) = this()
        .prepare_request(None, None, defaults, &none(), false)
        .unwrap();

    let (_, options) = this()
        .prepare_request(
            None,
            Some(b"http://example.com"),
            assoc([
                ("body", Value::Array(list([Value::Int(1), Value::Int(2)]))),
                (
                    "headers",
                    Value::Array(assoc([(
                        "Content-Type",
                        s("application/x-www-form-urlencoded; charset=utf-8"),
                    )])),
                ),
            ]),
            &defaults,
            false,
        )
        .unwrap();

    assert!(
        strings(at(&options, "headers"))
            .contains(&"Content-Type: application/x-www-form-urlencoded; charset=utf-8".to_owned())
    );
}

#[test]
fn testNormalizeBodyWithObjectWithoutPublicProperties() {
    let mut headers = none();
    let body = normalize_body(
        Value::Array(assoc([
            ("foo", s("bar")),
            ("baz", StdClass::object(none())),
        ])),
        &mut headers,
    )
    .unwrap();

    assert!(s("foo=bar").identical(&body));
}

#[test]
fn testNormalizeBodyMultipart() {
    let file = stream::fopen(b"php://memory", b"r+").unwrap().unwrap();
    stream::stream_context_set_option(
        &file,
        WrapperOrOptions::Wrapper(b"http"),
        Some(b"filename"),
        Some(s("test.txt")),
    )
    .unwrap();
    stream::stream_context_set_option(
        &file,
        WrapperOrOptions::Wrapper(b"http"),
        Some(b"content_type"),
        Some(s("text/plain")),
    )
    .unwrap();
    stream::fwrite(&file, b"foobarbaz").unwrap();
    stream::rewind(&file).unwrap();

    let mut headers = assoc([(
        "content-type",
        Value::Array(list([s(
            "Content-Type: multipart/form-data; boundary=ABCDEF",
        )])),
    )]);
    let body = assoc([
        ("foo[]", s("bar")),
        ("bar", Value::Array(list([Value::Resource(file)]))),
    ]);

    let body = normalize_body(Value::Array(body), &mut headers).unwrap();
    let callback = body
        .as_object()
        .and_then(|o| o.downcast_ref::<BodyCallback>())
        .unwrap();

    let mut result = Vec::new();
    loop {
        let data = callback.read(CHUNK_SIZE).unwrap();
        if data.is_empty() {
            break;
        }
        result.extend(data);
    }

    let expected = "--ABCDEF\r\nContent-Disposition: form-data; name=\"foo[]\"\r\n\r\nbar\r\n--ABCDEF\r\nContent-Disposition: form-data; name=\"bar[0]\"; filename=\"test.txt\"\r\nContent-Type: text/plain\r\n\r\nfoobarbaz\r\n--ABCDEF--\r\n";
    assert_eq!(expected, String::from_utf8(result).unwrap());
}

/// The file `provideNormalizeBodyMultipartForwardStream()` downloads.
const EMOJI_URL: &str = "https://github.githubassets.com/images/icons/emoji/unicode/1f44d.png";

/// `provideNormalizeBodyMultipartForwardStream()`'s `native` case:
/// `fopen($url, 'r')`.
fn native_stream() -> Value {
    plain_fopen::register();
    Value::Resource(stream::fopen(EMOJI_URL.as_bytes(), b"r").unwrap().unwrap())
}

/// Its `symfony` case: `HttpClient::create()->request('GET',
/// $url)->toStream()`.
fn symfony_stream() -> Value {
    let client = HttpClient::create(PhpArray::new(), 6, 50).unwrap();
    let response = client
        .request("GET", EMOJI_URL.as_bytes(), PhpArray::new())
        .unwrap();
    let stream = response.to_stream(true).unwrap().unwrap();
    Value::Resource(StreamWrapper::into_resource(stream))
}

/// Whether the download's host answers (group `network`).
fn network() -> bool {
    let reachable = ("github.githubassets.com", 443)
        .to_socket_addrs()
        .ok()
        .and_then(|mut addresses| addresses.next())
        .is_some_and(|address| {
            TcpStream::connect_timeout(&address, Duration::from_secs(5)).is_ok()
        });
    if !reachable {
        eprintln!("skipped: github.githubassets.com cannot be reached (group network)");
    }
    reachable
}

#[rstest]
#[case::native(native_stream)]
#[case::symfony(symfony_stream)]
fn testNormalizeBodyMultipartForwardStream(#[case] stream: fn() -> Value) {
    if !network() {
        return;
    }
    let body = assoc([("logo", stream())]);

    let mut headers = PhpArray::new();
    let body = normalize_body(Value::Array(body), &mut headers).unwrap();
    let callback = body
        .as_object()
        .and_then(|o| o.downcast_ref::<BodyCallback>())
        .unwrap();

    let mut result = Vec::new();
    loop {
        let data = callback.read(CHUNK_SIZE).unwrap();
        if data.is_empty() {
            break;
        }
        result.extend(data);
    }

    let first = |name: &str| {
        let Value::Array(lines) = at(&headers, name) else {
            panic!("no {name} header");
        };
        String::from_utf8(
            lines
                .values()
                .next()
                .unwrap()
                .to_php_string()
                .unwrap()
                .as_bytes()
                .to_vec(),
        )
        .unwrap()
    };
    let content_type = first("content-type");
    let boundary = content_type
        .strip_prefix("Content-Type: multipart/form-data; boundary=")
        .unwrap();
    assert!(!boundary.is_empty() && !boundary.contains('\n'));
    assert_eq!("Content-Length: 3086", first("content-length"));
    assert_eq!(3086, result.len());

    // `assertStringMatchesFormat()`, `%A` being one or more bytes.
    let head = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"logo\"; filename=\"1f44d.png\"\r\nContent-Type: image/png\r\n\r\n"
    );
    let tail = format!("\r\n--{boundary}--\r\n");
    assert!(result.starts_with(head.as_bytes()));
    assert!(result.ends_with(tail.as_bytes()));
    assert!(head.len() + tail.len() < result.len());
}

#[test]
fn testResolveUrl() {
    // provideResolveUrl(), from guzzle/psr7's UriResolverTest
    let cases: &[(&str, &str, &str)] = &[
        (RFC3986_BASE, "g", "http://a/b/c/g"),
        (RFC3986_BASE, "./g", "http://a/b/c/g"),
        (RFC3986_BASE, "g/", "http://a/b/c/g/"),
        (RFC3986_BASE, "/g", "http://a/g"),
        (RFC3986_BASE, "//g", "http://g/"),
        (RFC3986_BASE, "?y", "http://a/b/c/d;p?y"),
        (
            RFC3986_BASE,
            "?y={\"f\":1}",
            "http://a/b/c/d;p?y={%22f%22:1}",
        ),
        (RFC3986_BASE, "g{oof}y", "http://a/b/c/g{oof}y"),
        (RFC3986_BASE, "g?y", "http://a/b/c/g?y"),
        (RFC3986_BASE, "#s", "http://a/b/c/d;p?q#s"),
        (RFC3986_BASE, "g#s", "http://a/b/c/g#s"),
        (RFC3986_BASE, "g?y#s", "http://a/b/c/g?y#s"),
        (RFC3986_BASE, ";x", "http://a/b/c/;x"),
        (RFC3986_BASE, "g;x", "http://a/b/c/g;x"),
        (RFC3986_BASE, "g;x?y#s", "http://a/b/c/g;x?y#s"),
        (RFC3986_BASE, "", RFC3986_BASE),
        (RFC3986_BASE, ".", "http://a/b/c/"),
        (RFC3986_BASE, "./", "http://a/b/c/"),
        (RFC3986_BASE, "..", "http://a/b/"),
        (RFC3986_BASE, "../", "http://a/b/"),
        (RFC3986_BASE, "../g", "http://a/b/g"),
        (RFC3986_BASE, "../..", "http://a/"),
        (RFC3986_BASE, "../../", "http://a/"),
        (RFC3986_BASE, "../../g", "http://a/g"),
        (RFC3986_BASE, "../../../g", "http://a/g"),
        (RFC3986_BASE, "../../../../g", "http://a/g"),
        (RFC3986_BASE, "/./g", "http://a/g"),
        (RFC3986_BASE, "/../g", "http://a/g"),
        (RFC3986_BASE, "g.", "http://a/b/c/g."),
        (RFC3986_BASE, ".g", "http://a/b/c/.g"),
        (RFC3986_BASE, "g..", "http://a/b/c/g.."),
        (RFC3986_BASE, "..g", "http://a/b/c/..g"),
        (RFC3986_BASE, "./../g", "http://a/b/g"),
        (RFC3986_BASE, "foo////g", "http://a/b/c/foo////g"),
        (RFC3986_BASE, "./g/.", "http://a/b/c/g/"),
        (RFC3986_BASE, "g/./h", "http://a/b/c/g/h"),
        (RFC3986_BASE, "g/../h", "http://a/b/c/h"),
        (RFC3986_BASE, "g;x=1/./y", "http://a/b/c/g;x=1/y"),
        (RFC3986_BASE, "g;x=1/../y", "http://a/b/c/y"),
        (RFC3986_BASE, "g/h:123/i", "http://a/b/c/g/h:123/i"),
        // dot-segments in the query or fragment
        (RFC3986_BASE, "g?y/./x", "http://a/b/c/g?y/./x"),
        (RFC3986_BASE, "g?y/../x", "http://a/b/c/g?y/../x"),
        (RFC3986_BASE, "g#s/./x", "http://a/b/c/g#s/./x"),
        (RFC3986_BASE, "g#s/../x", "http://a/b/c/g#s/../x"),
        (RFC3986_BASE, "g#s/../x", "http://a/b/c/g#s/../x"),
        (RFC3986_BASE, "?y#s", "http://a/b/c/d;p?y#s"),
        // base with fragment
        ("http://a/b/c?q#s", "?y", "http://a/b/c?y"),
        // base with user info
        ("http://u@a/b/c/d;p?q", ".", "http://u@a/b/c/"),
        ("http://u:p@a/b/c/d;p?q", ".", "http://u:p@a/b/c/"),
        // path ending with slash or no slash at all
        ("http://a/b/c/d/", "e", "http://a/b/c/d/e"),
        // falsey relative parts
        (RFC3986_BASE, "//0", "http://0/"),
        (RFC3986_BASE, "0", "http://a/b/c/0"),
        (RFC3986_BASE, "?0", "http://a/b/c/d;p?0"),
        (RFC3986_BASE, "#0", "http://a/b/c/d;p?q#0"),
    ];
    for (base, url, expected) in cases {
        let resolved = resolve_url(parse(url), Some(&parse(base)), &none()).unwrap();
        assert_eq!(
            *expected,
            String::from_utf8(resolved.implode()).unwrap(),
            "{base} {url}"
        );
    }
}

#[test]
fn testResolveUrlWithoutScheme() {
    assert_invalid_argument(
        parse_url(b"localhost:8080", &none(), None).and_then(|url| resolve_url(url, None, &none())),
        "Unsupported scheme in \"localhost:8080\": \"http\" or \"https\" expected.",
    );
}

#[test]
fn testResolveBaseUrlWithoutScheme() {
    assert_invalid_argument(
        parse_url(b"localhost:8081", &none(), None)
            .and_then(|base| resolve_url(parse("/foo"), Some(&base), &none())),
        "Unsupported scheme in \"localhost:8081\": \"http\" or \"https\" expected.",
    );
}

#[test]
fn testParseMalformedUrl() {
    let cases: &[&[u8]] = &[
        b"http://foo.com\\bar",
        b"\\\\foo.com/bar",
        b"a\nb",
        b"a\nb",
        b"a\tb",
        b"\0foo",
        b"foo\0",
        b" foo",
        b"foo ",
        b"//",
        b"http://%6cocalhost/",
        b"http://local%68ost/",
        b"http://foo%2ecom/",
        "http://ü_x.example.com/".as_bytes(),
    ];
    for url in cases {
        assert_invalid_argument(parse_url(url, &none(), None), "Malformed URL");
    }
}

/// Scheme, authority, path, query and fragment.
type Parts = [Option<&'static str>; 5];

/// `provideParseUrl()`.
#[expect(clippy::too_many_lines, reason = "one data provider, as upstream's")]
fn provide_parse_url() -> Vec<(Parts, &'static str, PhpArray)> {
    vec![
        (
            [Some("http:"), Some("//example.com"), None, None, None],
            "http://Example.coM:80",
            none(),
        ),
        (
            [
                Some("https:"),
                Some("//xn--dj-kia8a.example.com:8000"),
                Some("/"),
                None,
                None,
            ],
            "https://DÉjà.Example.com:8000/",
            none(),
        ),
        (
            [None, None, Some("/f%20o.o"), Some("?a=b"), Some("#c")],
            "/f o%2Eo?a=b#c",
            none(),
        ),
        (
            [
                None,
                None,
                Some("/custom%7C2010-01-01%2000:00:00%7C2023-06-15%2005:50:35"),
                Some("?a=b"),
                Some("#c"),
            ],
            "/custom|2010-01-01 00:00:00|2023-06-15 05:50:35?a=b#c",
            none(),
        ),
        (
            [None, Some("//a:b@foo"), Some("/bar"), None, None],
            "//a:b@foo/bar",
            none(),
        ),
        (
            [None, Some("//a:b@foo"), Some("/b{}"), None, None],
            "//a:b@foo/b{}",
            none(),
        ),
        ([Some("http:"), None, None, None, None], "http:", none()),
        (
            [Some("http:"), None, Some("bar"), None, None],
            "http:bar",
            none(),
        ),
        (
            [None, None, Some("bar"), Some("?a=1&c=c"), None],
            "bar?a=a&b=b",
            assoc([("b", Value::Null), ("c", s("c")), ("a", Value::Int(1))]),
        ),
        (
            [
                None,
                None,
                Some("bar"),
                Some("?a=b+c&b=b-._~!$%26/%27()[]*%2B%2C;%3D:@%25%5C%5E%60%7B%7C%7D"),
                None,
            ],
            "bar?a=b+c",
            assoc([("b", s("b-._~!$&/'()[]*+,;=:@%\\^`{|}"))]),
        ),
        (
            [None, None, Some("bar"), Some("?a=b%2B%20c"), None],
            "bar?a=b+c",
            assoc([("a", s("b+ c"))]),
        ),
        (
            [None, None, Some("bar"), Some("?a[b]=c"), None],
            "bar",
            assoc([("a", Value::Array(assoc([("b", s("c"))])))]),
        ),
        (
            [None, None, Some("bar"), Some("?a[b[c]=d"), None],
            "bar?a[b[c]=d",
            none(),
        ),
        (
            [None, None, Some("bar"), Some("?a[b][c]=dd"), None],
            "bar?a[b][c]=d&e[f]=g",
            assoc([
                (
                    "a",
                    Value::Array(assoc([("b", Value::Array(assoc([("c", s("dd"))])))])),
                ),
                ("e[f]", Value::Null),
            ]),
        ),
        (
            [
                None,
                None,
                Some("bar"),
                Some("?a=b&a[b%20c]=d&e%3Df=%E2%9C%93"),
                None,
            ],
            "bar?a=b",
            assoc([
                ("a", Value::Array(assoc([("b c", s("d"))]))),
                ("e=f", s("✓")),
            ]),
        ),
        (
            [None, None, Some("bar"), Some("?a[b]=2"), None],
            "bar",
            php_array!["a[b]" => 1, "a" => php_array!["b" => 2]],
        ),
        (
            [
                None,
                None,
                Some("bar"),
                Some("?a=b&a=c&d=1&e[]=f&e[]=g"),
                None,
            ],
            "bar",
            php_array![
                php_array!["a" => "b"],
                php_array!["a" => "c"],
                php_array!["d" => true],
                php_array!["e[]" => "f"],
                php_array!["e[]" => "g"],
            ],
        ),
        (
            [None, None, Some("bar"), Some("?a=c&a=d&b=b&e=f"), None],
            "bar?a=a&a=b&b=b&c=c",
            php_array![
                php_array!["a" => "c"],
                php_array!["c" => Value::Null],
                php_array!["a" => "d"],
                php_array!["e" => "f"],
            ],
        ),
        (
            [None, None, Some("bar"), Some("?a=1&a=3&b=2"), None],
            "bar",
            php_array![
                php_array!["a" => 1],
                php_array!["b" => 2],
                php_array!["a" => 3],
            ],
        ),
        (
            [None, None, Some("bar"), Some("?1=a&1=b"), None],
            "bar?1=c",
            php_array![php_array![1 => "a"], php_array![1 => "b"]],
        ),
        (
            [
                None,
                None,
                Some("bar"),
                Some("?a=b%20c&a=%E2%9C%93&d%3De=f%26g"),
                None,
            ],
            "bar",
            php_array![
                php_array!["a" => "b c"],
                php_array!["a" => "✓"],
                php_array!["d=e" => "f&g"],
            ],
        ),
        // IDNA 2008 compliance
        (
            [
                Some("https:"),
                Some("//xn--fuball-cta.test"),
                None,
                None,
                None,
            ],
            "https://fußball.test",
            none(),
        ),
        // a "%" that doesn't start a percent-encoded triplet is a literal one, decoding must not make it start one
        (
            [None, None, Some("/100%"), Some("?a=%&b=%z"), Some("#%")],
            "/100%?a=%&b=%z#%",
            none(),
        ),
        (
            [None, Some("//a%:b%c@foo"), Some("/"), None, None],
            "//a%:b%c@foo/",
            none(),
        ),
        (
            [
                None,
                None,
                Some("/%%32e%%32e/%2%45/%%32E/%%32E"),
                None,
                None,
            ],
            "/%%32%65%%32%65/%2%45/%%32E/%%32%45",
            none(),
        ),
        (
            [None, None, Some("/%25.%2F%25%2f"), None, None],
            "/%25%2E%2F%25%2f",
            none(),
        ),
    ]
}

#[test]
fn testParseUrl() {
    let cases = provide_parse_url();
    for (expected, url, query) in cases {
        let [scheme, authority, path, query_part, fragment] =
            expected.map(|p| p.map(|p| p.as_bytes().to_vec()));
        let expected = UrlParts {
            scheme,
            authority,
            path,
            query: query_part,
            fragment,
        };

        assert_eq!(
            expected,
            parse_url(url.as_bytes(), &query, None).unwrap(),
            "{url}"
        );
    }
}

#[test]
fn testRemoveDotSegments() {
    // provideRemoveDotSegments()
    let cases: &[(&str, &str)] = &[
        ("", ""),
        ("", "."),
        ("", ".."),
        ("a", "./a"),
        ("a", "../a"),
        ("/a/b", "/a/./b"),
        ("/b/", "/a/../b/."),
        ("/a//b/", "/a///../b/."),
        ("/a/", "/a/b/.."),
        ("/a///b", "/a///b"),
        ("/", "/."),
        ("/", "/.."),
        ("/", "a/.."),
        ("a/c", "a/b/../c"),
        ("/c", "/a/b/../../../c"),
        ("/a/.../.b/c./", "/a/.../.b/c./."),
    ];
    for (expected, url) in cases {
        assert_eq!(
            expected.as_bytes(),
            remove_dot_segments(url.as_bytes()),
            "{url}"
        );
    }
}

#[test]
fn testAuthBearerOption() {
    let (_, options) = this()
        .prepare_request(
            Some(b"POST"),
            Some(b"http://example.com"),
            assoc([("auth_bearer", s("foobar"))]),
            &options_defaults(),
            false,
        )
        .unwrap();
    assert_eq!(
        vec!["Accept: */*", "Authorization: Bearer foobar"],
        strings(at(&options, "headers"))
    );
    let Value::Array(normalized) = at(&options, "normalized_headers") else {
        panic!("normalized_headers is not an array");
    };
    assert_eq!(
        vec!["Authorization: Bearer foobar"],
        strings(at(normalized, "authorization"))
    );
}

#[test]
fn testInvalidAuthBearerOption() {
    assert_invalid_argument(
        this().prepare_request(
            Some(b"POST"),
            Some(b"http://example.com"),
            assoc([("auth_bearer", StdClass::object(none()))]),
            &options_defaults(),
            false,
        ),
        "Option \"auth_bearer\" must be a string, \"stdClass\" given.",
    );
}

#[test]
fn testInvalidAuthBearerValue() {
    assert_invalid_argument(
        this().prepare_request(
            Some(b"POST"),
            Some(b"http://example.com"),
            assoc([("auth_bearer", s("a\nb"))]),
            &options_defaults(),
            false,
        ),
        "Invalid character found in option \"auth_bearer\".",
    );
}

#[test]
fn testSetAuthBasicAndBearerOptions() {
    assert_invalid_argument(
        this().prepare_request(
            Some(b"POST"),
            Some(b"http://example.com"),
            assoc([("auth_bearer", s("foo")), ("auth_basic", s("foo:bar"))]),
            &options_defaults(),
            false,
        ),
        "Define either the \"auth_basic\" or the \"auth_bearer\" option, setting both is not supported.",
    );
}

#[test]
fn testSetJSONAndBodyOptions() {
    assert_invalid_argument(
        this().prepare_request(
            Some(b"POST"),
            Some(b"http://example.com"),
            assoc([
                ("json", Value::Array(assoc([("foo", s("bar"))]))),
                ("body", s("<html/>")),
            ]),
            &options_defaults(),
            false,
        ),
        "Define either the \"json\" or the \"body\" option, setting both is not supported",
    );
}

#[test]
fn testPrepareAuthBasic() {
    // providePrepareAuthBasic()
    let cases: Vec<(Value, &str)> = vec![
        (s("foo:bar"), "Zm9vOmJhcg=="),
        (Value::Array(list([s("foo"), s("bar")])), "Zm9vOmJhcg=="),
        (s("foo"), "Zm9v"),
        (Value::Array(list([s("foo")])), "Zm9v"),
    ];
    for (arg, result) in cases {
        let (_, options) = this()
            .prepare_request(
                Some(b"POST"),
                Some(b"http://example.com"),
                assoc([("auth_basic", arg)]),
                &options_defaults(),
                false,
            )
            .unwrap();
        let Value::Array(normalized) = at(&options, "normalized_headers") else {
            panic!("normalized_headers is not an array");
        };
        assert_eq!(
            format!("Authorization: Basic {result}"),
            strings(at(normalized, "authorization"))[0]
        );
    }
}

fn hex(bytes: &[u8]) -> String {
    php2rs_compatibility_tools::value::url::bin2hex(bytes)
        .into_iter()
        .map(char::from)
        .collect()
}

#[test]
fn testNormalizePeerFingerprint() {
    // provideFingerprints(): hash($algo, $algo) for each algorithm
    let mut cases: Vec<(String, PhpArray)> = Vec::new();
    for (algo, hash) in [
        ("md5", hex(&Md5::digest(b"md5"))),
        ("sha1", hex(&Sha1::digest(b"sha1"))),
        ("sha256", hex(&Sha256::digest(b"sha256"))),
    ] {
        cases.push((hash.clone(), assoc([(algo, s(&hash))])));
    }
    cases.push((
        "AAAA:BBBB:CCCC:DDDD:EEEE:FFFF:GGGG:HHHH:IIII:JJJJ:KKKK".to_owned(),
        assoc([(
            "pin-sha256",
            Value::Array(list([s("AAAABBBBCCCCDDDDEEEEFFFFGGGGHHHHIIIIJJJJKKKK")])),
        )]),
    ));
    for (fingerprint, expected) in cases {
        assert!(
            Value::Array(expected).identical(&Value::Array(
                normalize_peer_fingerprint(&s(&fingerprint)).unwrap()
            )),
            "{fingerprint}"
        );
    }
}

#[test]
fn testNormalizePeerFingerprintException() {
    assert_invalid_argument(
        normalize_peer_fingerprint(&s("foo")),
        "Cannot auto-detect fingerprint algorithm for \"foo\".",
    );
}

#[test]
fn testNormalizePeerFingerprintTypeException() {
    assert_invalid_argument(
        normalize_peer_fingerprint(&StdClass::object(none())),
        "Option \"peer_fingerprint\" must be string or array, \"stdClass\" given.",
    );
}

// Not upstream tests: the multipart body of a file stream, with its
// content length.

#[test]
fn multipart_body_from_a_file_stream() {
    let dir = std::env::temp_dir().join(format!("http-client-multipart-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("test.txt");
    std::fs::write(&path, "foobarbaz").unwrap();
    let file =
        php2rs_compatibility_tools::value::stream::fopen(path.to_str().unwrap().as_bytes(), b"r")
            .unwrap()
            .unwrap();

    let mut headers = assoc([(
        "content-type",
        Value::Array(list([s(
            "Content-Type: multipart/form-data; boundary=ABCDEF",
        )])),
    )]);
    let body = Value::Array(assoc([
        ("foo[]", s("bar")),
        ("bar", Value::Array(list([Value::Resource(file)]))),
    ]));

    let body = normalize_body(body, &mut headers).unwrap();
    let callback = body
        .as_object()
        .and_then(|o| o.downcast_ref::<BodyCallback>())
        .unwrap();

    let mut result = Vec::new();
    loop {
        let data = callback.read(CHUNK_SIZE).unwrap();
        if data.is_empty() {
            break;
        }
        result.extend(data);
    }

    let expected = "--ABCDEF\r\nContent-Disposition: form-data; name=\"foo[]\"\r\n\r\nbar\r\n--ABCDEF\r\nContent-Disposition: form-data; name=\"bar[0]\"; filename=\"test.txt\"\r\nContent-Type: text/plain\r\n\r\nfoobarbaz\r\n--ABCDEF--\r\n";
    assert_eq!(expected, String::from_utf8(result).unwrap());
    assert_eq!(
        vec![format!("Content-Length: {}", expected.len())],
        strings(at(&headers, "content-length"))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn json_option_sets_body_and_content_type() {
    let (_, options) = this()
        .prepare_request(
            Some(b"POST"),
            Some(b"http://example.com"),
            assoc([(
                "json",
                Value::Array(assoc([("a", s("<'&\">")), ("f", Value::Float(1.0))])),
            )]),
            &options_defaults(),
            false,
        )
        .unwrap();
    assert!(
        s("{\"a\":\"\\u003C\\u0027\\u0026\\u0022\\u003E\",\"f\":1.0}")
            .identical(at(&options, "body"))
    );
    assert_eq!(
        vec![
            "Content-Type: application/json",
            "Accept: */*",
            "Content-Length: 46"
        ],
        strings(at(&options, "headers"))
    );
}

#[test]
fn unsupported_option_names_alternatives() {
    assert_invalid_argument(
        this().prepare_request(
            Some(b"GET"),
            Some(b"http://example.com"),
            assoc([("timeot", Value::Int(1))]),
            &options_defaults(),
            false,
        ),
        "Unsupported option \"timeot\" passed to \"Symfony\\Component\\HttpClient\\Tests\\HttpClientTraitTest\", did you mean \"timeout\"?",
    );
}

#[test]
fn testNormalizeHeadersKeepsRepeatedLines() {
    let check = |expected: PhpArray, headers: PhpArray| {
        assert_eq!(expected, normalize_headers(&Value::Array(headers)).unwrap());
    };

    check(
        php_array!["x-foo" => php_array!["X-Foo: a", "x-foo: c"], "x-bar" => php_array!["X-Bar: b"]],
        php_array![0 => "X-Foo: a", "X-Bar" => "b", 1 => "x-foo: c"],
    );
    check(
        php_array!["x-foo" => php_array!["X-Foo: b"]],
        php_array!["X-Foo" => "a", 0 => "X-Foo: b"],
    );
    check(
        php_array!["x-foo" => php_array!["x-foo: c"]],
        php_array![0 => "X-Foo: a", 1 => "X-Foo: b", "x-foo" => "c"],
    );
}

/// The boundary that `normalizeBody($body, $headers)` adds.
fn boundary_of(body: PhpArray, mut headers: PhpArray) -> String {
    normalize_body(Value::Array(body), &mut headers).unwrap();
    let content_type = strings(at(&headers, "content-type")).remove(0);
    let (_, boundary) = content_type.split_once("; boundary=").unwrap();
    boundary.to_owned()
}

#[test]
fn testNormalizeBodyMultipartBoundaryIsNotDerivedFromThePreviousOne() {
    let boundary = || {
        let file = stream::fopen(b"php://memory", b"r").unwrap().unwrap();
        boundary_of(php_array!["foo" => Value::Resource(file)], none())
    };
    let (first, second) = (boundary(), boundary());

    let standard = format!("{}==", first.replace('-', "+").replace('_', "/"));
    let decoded = php2rs_compatibility_tools::value::base64::decode(standard.as_bytes());
    let hash = xxhash_rust::xxh3::xxh3_128(&decoded).to_be_bytes();
    let derived = php2rs_compatibility_tools::value::base64::encode(&hash)
        .replace('+', "-")
        .replace('/', "_");

    assert_ne!(derived.trim_end_matches('='), second);
}

#[test]
fn testNormalizeBodyMultipartBoundaryChangesWithEachBody() {
    let boundary = || {
        let content_type = php_array!["Content-Type: multipart/form-data"];
        boundary_of(
            php_array!["foo" => "bar"],
            php_array!["content-type" => content_type],
        )
    };

    assert_ne!(boundary(), boundary());
}

/// `while ('' !== $data = $body(self::$CHUNK_SIZE)) { $result .= $data; }`.
fn read_all(body: &Value) -> Result<Vec<u8>, Exception> {
    let body = body
        .as_object()
        .and_then(|o| o.downcast_ref::<BodyCallback>())
        .unwrap();
    let mut result = Vec::new();
    loop {
        let data = body.read(CHUNK_SIZE)?;
        if data.is_empty() {
            return Ok(result);
        }
        result.extend(data);
    }
}

#[rstest]
#[case(php_array!["Content-Length: 9"], true)]
#[case(php_array!["HTTP/1.1 302 Found", "Content-Length: 0", "HTTP/1.1 200 OK", "Content-Length: 9"], true)]
#[case(php_array!["Content-Length: 9", "Transfer-Encoding: chunked"], false)]
#[case(php_array!["Content-Length: 9, 9"], false)]
fn testNormalizeBodyMultipartForwardStreamContentLength(
    #[case] response_headers: PhpArray,
    #[case] has_content_length: bool,
) {
    let info = php_array!["response_headers" => response_headers];
    let response = MockResponse::new("foobarbaz", info);
    let client = MockHttpClient::with_factory(ResponseFactory::response(response));
    let file = client
        .request("GET", b"http://example.com/file", none())
        .unwrap()
        .to_stream(true)
        .unwrap()
        .unwrap();
    let file = Value::Resource(StreamWrapper::into_resource(file));

    let mut headers = none();
    let body = normalize_body(Value::Array(php_array!["file" => file]), &mut headers).unwrap();
    let result = String::from_utf8(read_all(&body).unwrap()).unwrap();

    assert!(result.contains("\r\n\r\nfoobarbaz\r\n"));
    let content_length = format!("Content-Length: {}", result.len());
    assert_eq!(
        has_content_length.then(|| vec![content_length]),
        headers.get(&"content-length".into()).map(strings)
    );
}

#[rstest]
#[case::longer(
    "foobarbaz",
    "Uploaded stream is longer than expected for body part \"file\"."
)]
#[case::shorter(
    "foo",
    "Uploaded stream is shorter than expected for body part \"file\"."
)]
fn testNormalizeBodyMultipartStreamNotMatchingItsLength(
    #[case] content: &str,
    #[case] expected_message: &str,
) {
    let path = std::env::temp_dir().join(format!(
        "sf-http-client-{}-{}",
        std::process::id(),
        content.len()
    ));
    fs::write(&path, "foobar").unwrap();
    let file = stream::fopen(path.to_str().unwrap().as_bytes(), b"r")
        .unwrap()
        .unwrap();

    let body = php_array!["file" => Value::Resource(file)];
    let body = normalize_body(Value::Array(body), &mut none()).unwrap();
    fs::write(&path, content).unwrap();

    let e = read_all(&body).unwrap_err();
    drop(body);
    fs::remove_file(&path).unwrap();
    assert!(e.is_a("Symfony\\Component\\HttpClient\\Exception\\TransportException"));
    assert_eq!(expected_message, e.message().to_string());
}

/// `self::prepareRequest('GET', $url, $options, $defaults)`.
fn prepare(
    url: &str,
    options: PhpArray,
    defaults: &PhpArray,
) -> Result<(UrlParts, PhpArray), Exception> {
    this()
        .prepare_request(Some(b"GET"), Some(url.as_bytes()), options, defaults, false)
        .map(|(url, options)| (url.unwrap(), options))
}

#[rstest]
#[case(
    "https://user:secret\n@example.com/",
    none(),
    "Malformed URL: CR/LF/TAB characters are not allowed."
)]
#[case(
    "https://user:sec\\ret@example.com/",
    none(),
    "Malformed URL: backslashes are not allowed."
)]
#[case(
    "https://user:secret@example.com/ ",
    none(),
    "Malformed URL: leading/trailing ASCII control characters or spaces are not allowed."
)]
#[case("https://user:secret@/", none(), "Malformed URL.")]
#[case(
    "ftp://user:secret@example.com/",
    none(),
    "Unsupported scheme: \"http\" or \"https\" expected."
)]
#[case(
    "//user:secret@example.com/",
    none(),
    "Invalid URL: scheme is missing. Did you forget to add \"http(s)://\"?"
)]
#[case("/foo", php_array!["base_uri" => "https://user:secret\n@example.com/"], "Malformed URL: CR/LF/TAB characters are not allowed.")]
#[case("/foo", php_array!["base_uri" => "//user:secret@example.com/"], "Invalid URL: scheme is missing. Did you forget to add \"http(s)://\"?")]
#[case(
    "https:user:secret@example.com/",
    none(),
    "Invalid URL: host is missing."
)]
#[case("/foo", php_array!["base_uri" => "user@example.com/"], "Invalid \"base_uri\" option: host or scheme is missing.")]
fn testInvalidUrlWithUserInfo(
    #[case] url: &str,
    #[case] options: PhpArray,
    #[case] expected_message: &str,
) {
    assert_invalid_argument(prepare(url, options, &options_defaults()), expected_message);
}

#[test]
fn testParseUrlKeepsIpv6ZoneIdentifier() {
    assert_eq!(
        Some(b"//[fe80::1%25eth0]:8080".to_vec()),
        parse("http://[FE80::1%25eth0]:8080/").authority
    );
}

#[rstest]
#[case("http://example.com/a/%%32%65%%32%65/b?%%32%65=%%34%31#%%32%65")]
#[case("http://u%%34%31:p%%34%31@example.com/%2%45%2%65/%%%32%32%65")]
#[case("/%%%%32%35%32%65/%25%32%65/%2525%2e/% %32%65")]
fn testParseUrlIsIdempotent(#[case] url: &str) {
    let parsed = parse(url);

    assert_eq!(parsed, parse_url(&parsed.implode(), &none(), None).unwrap());
}

#[test]
fn testRemoveDotSegmentsOfLongPaths() {
    let start = Instant::now();
    let check = |expected: &str, path: &str| {
        assert!(expected.as_bytes() == remove_dot_segments(path.as_bytes()));
    };

    let path = format!("/a{}", "/".repeat(200_000));
    check(&path, &path);
    check("/a/", &format!("/a{}", "/.".repeat(100_000)));
    check(
        "/",
        &format!("{}{}", "/a".repeat(100_000), "/..".repeat(100_000)),
    );
    check("a", &format!("{}a", "../".repeat(100_000)));

    assert!(start.elapsed() < Duration::from_secs(4));
}

#[rstest]
#[case(php_array!["Authorization" => "Bearer secret\n"])]
#[case(php_array!["Authorization" => php_array!["Bearer secret\r"]])]
#[case(php_array!["Authorization: Bearer secret\0"])]
fn testInvalidHeaderValue(#[case] headers: PhpArray) {
    assert_invalid_argument(
        prepare(
            "http://example.com",
            php_array!["headers" => headers],
            &options_defaults(),
        ),
        "Invalid value for header \"Authorization\": CR/LF/NUL found.",
    );
}

#[test]
fn testInvalidHeaderName() {
    let headers = php_array!["X-Foo\nsecret" => "bar"];
    assert_invalid_argument(
        prepare(
            "http://example.com",
            php_array!["headers" => headers],
            &options_defaults(),
        ),
        "Invalid header name: CR/LF/NUL found.",
    );
}

#[test]
fn testNullAuthNtlmOptionWithoutNtlmSupport() {
    let prepare = |auth_ntlm: Value| {
        prepare(
            "http://example.com",
            php_array!["auth_ntlm" => auth_ntlm],
            &options_defaults(),
        )
    };

    let (_, options) = prepare(Value::Null).unwrap();
    assert!(at(&options, "auth_ntlm").is_null());

    assert_invalid_argument(
        prepare(s("foo:bar")),
        "Option \"auth_ntlm\" is not supported by",
    );
}

#[test]
fn testPrepareRequestMovesUserinfoToAuthBasic() {
    let authorization = |options: &PhpArray| {
        let Value::Array(headers) = at(options, "normalized_headers") else {
            panic!("the normalized headers");
        };
        headers.get(&"authorization".into()).map(strings)
    };
    let basic = |credentials: &str| {
        let credentials = php2rs_compatibility_tools::value::base64::encode(credentials.as_bytes());
        format!("Authorization: Basic {credentials}")
    };
    let check = |url, options, expected: &str| {
        let (url, options) = prepare(url, options, &options_defaults()).unwrap();
        assert_eq!("http://example.com/", url.to_string());
        assert_eq!(Some(vec![expected.to_owned()]), authorization(&options));
        options
    };

    let proxy = "http://user:pass@proxy.example:3128";
    let options = check(
        "http://foo:bar%3Dbar@example.com/",
        php_array!["proxy" => proxy],
        &basic("foo:bar=bar"),
    );
    assert!(strings(at(&options, "headers")).contains(&basic("foo:bar=bar")));
    assert_eq!(&s(proxy), at(&options, "proxy"));

    check("http://foo@example.com/", none(), &basic("foo:"));

    let base_uri = php_array!["base_uri" => "http://foo:bar@example.com/api/"];
    let (_, defaults) = this()
        .prepare_request(None, None, base_uri, &options_defaults(), false)
        .unwrap();
    let (url, options) = prepare("users", none(), &defaults).unwrap();
    assert_eq!("http://example.com/api/users", url.to_string());
    assert_eq!(Some(vec![basic("foo:bar")]), authorization(&options));

    let url = "http://foo:bar@example.com/";
    check(
        url,
        php_array!["auth_basic" => "baz:qux"],
        &basic("baz:qux"),
    );
    check(
        url,
        php_array!["auth_bearer" => "baz"],
        "Authorization: Bearer baz",
    );
    check(
        url,
        php_array!["headers" => php_array!["Authorization" => "Custom baz"]],
        "Authorization: Custom baz",
    );

    let (url, options) = this()
        .prepare_request(
            Some(b"GET"),
            Some(url.as_bytes()),
            php_array!["auth_ntlm" => "baz:qux"],
            &options_defaults(),
            true,
        )
        .unwrap();
    assert_eq!("http://example.com/", url.unwrap().to_string());
    assert_eq!(None, authorization(&options));
}

const PROXY_VARS: [&str; 6] = [
    "http_proxy",
    "HTTP_PROXY",
    "https_proxy",
    "HTTPS_PROXY",
    "all_proxy",
    "ALL_PROXY",
];

/// Unsets the proxy variables, now and when it is dropped.
struct NoProxyVars;

impl NoProxyVars {
    fn new() -> Self {
        Self::unset();
        Self
    }

    fn unset() {
        for name in PROXY_VARS {
            set_server_var(name, None);
            set_env_var(name, None);
        }
    }
}

impl Drop for NoProxyVars {
    fn drop(&mut self) {
        Self::unset();
    }
}

type Vars = &'static [(&'static str, &'static str)];

/// `$_ENV` and `putenv()` are one here, so the `$env` and `$getenv` of a
/// case are too.
#[rstest]
#[case::http_proxy_only_in_server(None, "http:", &[("HTTP_PROXY", "http://header.example:3128")], &[])]
#[case::http_proxy_only_in_server_https(None, "https:", &[("HTTP_PROXY", "http://header.example:3128")], &[])]
#[case::http_proxy_from_getenv(Some("http://env.example:3128"), "http:", &[], &[("HTTP_PROXY", "http://env.example:3128")])]
#[case::http_proxy_from_getenv_https(Some("http://env.example:3128"), "https:", &[], &[("HTTP_PROXY", "http://env.example:3128")])]
#[case::http_proxy_from_getenv_over_server(Some("http://env.example:3128"), "http:", &[("HTTP_PROXY", "http://header.example:3128")], &[("HTTP_PROXY", "http://env.example:3128")])]
#[case::http_proxy_lower_case(Some("http://lower.example:3128"), "http:", &[("http_proxy", "http://lower.example:3128")], &[])]
#[case::lower_case_over_upper_case(Some("http://lower.example:3128"), "http:", &[("http_proxy", "http://lower.example:3128")], &[("HTTP_PROXY", "http://env.example:3128")])]
#[case::https_proxy_lower_case(Some("http://secure.example:3128"), "https:", &[("https_proxy", "http://secure.example:3128")], &[])]
#[case::https_proxy(Some("http://secure.example:3128"), "https:", &[("HTTPS_PROXY", "http://secure.example:3128")], &[])]
#[case::https_proxy_is_not_used_for_http(None, "http:", &[("https_proxy", "http://secure.example:3128")], &[])]
#[case::all_proxy_lower_case(Some("http://all.example:3128"), "http:", &[("all_proxy", "http://all.example:3128")], &[])]
#[case::all_proxy(Some("http://all.example:3128"), "https:", &[("ALL_PROXY", "http://all.example:3128")], &[])]
#[case::all_proxy_when_http_proxy_is_only_in_server(Some("http://all.example:3128"), "http:", &[("all_proxy", "http://all.example:3128"), ("HTTP_PROXY", "http://header.example:3128")], &[])]
fn testProxyUrlFromEnvironment(
    #[case] expected: Option<&str>,
    #[case] scheme: &str,
    #[case] server: Vars,
    #[case] env: Vars,
) {
    let _guard = set_up();
    let _vars = NoProxyVars::new();
    for (name, value) in server {
        set_server_var(name, Some(value));
    }
    for (name, value) in env {
        set_env_var(name, Some(value));
    }

    let url = parse(&format!("{scheme}//example.com/"));
    assert_eq!(
        expected.map(|url| url.as_bytes().to_vec()),
        get_proxy_url(None, &url)
    );
}

/// `QueryValueEnum::Destination` of Fixtures/QueryValueEnum.php.
fn destination() -> Value {
    Value::new_object(EnumCase::new(
        "Symfony\\Component\\HttpClient\\Tests\\Fixtures\\QueryValueEnum",
        "Destination",
        Some(s("des tination")),
    ))
}

#[test]
fn testNormalizeBodyWithPairs() {
    let mut headers = none();
    let body = php_array![
        php_array!["a" => "b c"],
        php_array!["a" => destination()],
        php_array!["d" => Value::Null],
        php_array!["e[]" => 1],
    ];
    let body = normalize_body(Value::Array(body), &mut headers).unwrap();

    assert_eq!(s("a=b+c&a=des+tination&e%5B%5D=1"), body);
    assert_eq!(
        vec!["Content-Type: application/x-www-form-urlencoded".to_owned()],
        strings(at(&headers, "content-type"))
    );
}

#[test]
fn testNormalizeBodyMultipartWithPairs() {
    let file = stream::fopen(b"php://memory", b"r+").unwrap().unwrap();
    stream::stream_context_set_option(
        &file,
        WrapperOrOptions::Wrapper(b"http"),
        Some(b"filename"),
        Some(s("test.txt")),
    )
    .unwrap();
    stream::fwrite(&file, b"foobarbaz").unwrap();
    stream::rewind(&file).unwrap();

    let mut headers = php_array![
        "content-type" => php_array!["Content-Type: multipart/form-data; boundary=ABCDEF"],
    ];
    let body = php_array![
        php_array!["foo" => "bar"],
        php_array!["foo" => Value::Resource(file)],
    ];
    let body = normalize_body(Value::Array(body), &mut headers).unwrap();

    let expected = "--ABCDEF\r\nContent-Disposition: form-data; name=\"foo\"\r\n\r\nbar\r\n--ABCDEF\r\nContent-Disposition: form-data; name=\"foo\"; filename=\"test.txt\"\r\nContent-Type: application/octet-stream\r\n\r\nfoobarbaz\r\n--ABCDEF--\r\n";
    assert_eq!(
        expected,
        String::from_utf8(read_all(&body).unwrap()).unwrap()
    );
}

#[test]
fn testNormalizeBodyWithInvalidPairs() {
    let body = php_array![php_array!["a" => "b"], php_array!["c" => php_array!["d"]],];
    assert_invalid_argument(
        normalize_body(Value::Array(body), &mut none()),
        "Invalid value for option \"body\": item #1 of the list must be an array with a single name => value entry where value is a scalar, a Stringable, a BackedEnum, a stream or null.",
    );
}

/// `self::parseUrl('http://example.com', $query)['query']`.
fn query_of(query: &PhpArray) -> String {
    let parts = parse_url(b"http://example.com", query, None).unwrap();
    String::from_utf8(parts.query.unwrap()).unwrap()
}

#[test]
fn testParseUrlWithStringableQueryPair() {
    /// The anonymous class of the test.
    #[derive(Debug)]
    struct Stringable;

    impl PhpObject for Stringable {
        fn class(&self) -> &'static str {
            "Stringable@anonymous"
        }

        fn properties(&self) -> PhpArray {
            PhpArray::new()
        }

        fn to_php_string(&self) -> Option<PhpString> {
            Some(PhpString::from("b c"))
        }

        fn is_stringable(&self) -> bool {
            true
        }
    }

    let query = php_array![
        php_array!["a" => Value::new_object(Stringable)],
        php_array!["a" => "d"],
    ];
    assert_eq!("?a=b%20c&a=d", query_of(&query));
}

#[test]
fn testParseUrlWithBackedEnumQueryPair() {
    let query = php_array![php_array!["a" => destination()], php_array!["a" => "d"]];
    assert_eq!("?a=des%20tination&a=d", query_of(&query));
    assert_eq!(
        "?a=des%20tination",
        query_of(&php_array!["a" => destination()])
    );
}

#[rstest]
#[case(Value::from("c"))]
#[case(Value::Array(none()))]
#[case(Value::Array(php_array!["c" => "d", "e" => "f"]))]
#[case(Value::Array(php_array!["c", "d"]))]
#[case(Value::Array(php_array!["c" => php_array!["d"]]))]
#[case(Value::Array(php_array!["c" => StdClass::object(none())]))]
fn testParseUrlWithInvalidQueryPairs(#[case] second: Value) {
    let query = php_array![php_array!["a" => "b"], second];
    assert_invalid_argument(
        parse_url(b"http://example.com", &query, None),
        "Invalid value for option \"query\": item #1 of the list must be an array with a single name => value entry",
    );
}

#[test]
fn testNormalizeBodyAllowsRepeatedObjects() {
    let item = StdClass::object(php_array!["id" => 42]);
    let body = Value::Array(php_array!["a" => item.clone(), "b" => item]);

    let body = normalize_body(body, &mut none()).unwrap();
    assert!(s("a%5Bid%5D=42&b%5Bid%5D=42").identical(&body));
}

/// `$order->line = (object) ['order' => $order]`.
#[derive(Debug, Default)]
struct Order(OnceLock<Value>);

impl PhpObject for Order {
    fn class(&self) -> &'static str {
        "stdClass"
    }

    fn properties(&self) -> PhpArray {
        let line = self.0.get().cloned().unwrap_or(Value::Null);
        php_array!["line" => line]
    }
}

#[test]
fn testNormalizeBodyRejectsCircularObjectReferences() {
    let order = Arc::new(Order::default());
    let object = Value::Object(Arc::clone(&order) as Arc<dyn PhpObject>);
    order
        .0
        .set(StdClass::object(php_array!["order" => object.clone()]))
        .unwrap();

    let error =
        normalize_body(Value::Array(php_array!["order" => object]), &mut none()).unwrap_err();
    assert!(
        error.is_a("Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException"),
        "{error}"
    );
}

#[test]
fn testMultipartLengthAccountsForTheStreamOffset() {
    let file = stream::fopen(b"php://memory", b"r+").unwrap().unwrap();
    stream::fwrite(&file, b"skipped payload").unwrap();
    stream::fseek(&file, 8, 0).unwrap();

    let mut headers = PhpArray::new();
    let body = Value::Array(php_array!["file" => Value::Resource(file)]);
    let body = normalize_body(body, &mut headers).unwrap();
    let callback = body
        .as_object()
        .and_then(|o| o.downcast_ref::<BodyCallback>())
        .unwrap();
    let mut result = Vec::new();
    loop {
        let data = callback.read(CHUNK_SIZE).unwrap();
        if data.is_empty() {
            break;
        }
        result.extend(data);
    }

    let result = String::from_utf8(result).unwrap();
    assert!(result.contains("\r\n\r\npayload\r\n"), "{result}");
    assert_eq!(
        vec![format!("Content-Length: {}", result.len())],
        strings(at(&headers, "content-length"))
    );
}

#[test]
fn testMultipartStreamThatWasNotRewound() {
    let file = stream::fopen(b"php://memory", b"r+").unwrap().unwrap();
    stream::fwrite(&file, b"payload").unwrap();

    let body = Value::Array(php_array!["file" => Value::Resource(file)]);
    let error = normalize_body(body, &mut PhpArray::new()).unwrap_err();
    assert!(
        error.is_a("Symfony\\Component\\HttpClient\\Exception\\TransportException"),
        "{error}"
    );
    assert_eq!(
        "Uploaded stream ended for body part \"file\".",
        error.message().to_string()
    );
}
