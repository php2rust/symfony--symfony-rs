//! HttpClientTraitTest.php at symfony/http-client
//! f892301df77ac25613b19fc2450139c950d1368a. Names and assertions are
//! PHPUnit's; each data provider is a table, run case by case. The test
//! class uses the trait, so `__CLASS__` is the test class.
//!
//! `testNormalizeBodyMultipartForwardStream` (group `network`) downloads
//! a file with PHP's `http://` wrapper (`fopen()`, registered by
//! `plain_fopen::register()`) and with a client's `toStream()`; it skips,
//! with a note on stderr, when the host cannot be reached.
//!
//! Upstream: symfony/http-client Tests/HttpClientTraitTest.php

use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use md5::Md5;
use php_value::object::StdClass;
use php_value::stream::{self, WrapperOrOptions};
use php_value::{PhpArray, Value};
use rstest::rstest;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use symfony_http_client::contracts::HttpClientInterface as _;
use symfony_http_client::http_client_trait::{
    BodyCallback, CHUNK_SIZE, normalize_body, normalize_peer_fingerprint, parse_url,
    remove_dot_segments, resolve_url,
};
use symfony_http_client::internal::plain_fopen;
use symfony_http_client::response::stream_wrapper::StreamWrapper;
use symfony_http_client::{Exception, HttpClient, HttpClientTrait, UrlParts};
use symfony_http_client_contracts::options_defaults;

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
        "Invalid character found in option \"auth_bearer\": \"a\\nb\".",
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
    php_value::url::bin2hex(bytes)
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
    let file = php_value::stream::fopen(path.to_str().unwrap().as_bytes(), b"r")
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
