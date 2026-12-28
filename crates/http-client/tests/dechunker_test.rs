//! DechunkerTest.php at symfony/http-client
//! 76286980ba2eb91cff4e7de054ddcae2de9bbf50. Names and assertions are
//! PHPUnit's; each data provider is a table, run case by case.
//!
//! Upstream: symfony/http-client Tests/Internal/DechunkerTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_http_client::internal::dechunker::Dechunker;

/// `provideValidChunkedData()`.
const VALID: &[(&str, &[u8], &[u8])] = &[
    (
        "single chunk",
        b"hello world",
        b"b\r\nhello world\r\n0\r\n\r\n",
    ),
    (
        "multiple chunks",
        b"Symfony is awesome!",
        b"8\r\nSymfony \r\n5\r\nis aw\r\n6\r\nesome!\r\n0\r\n\r\n",
    ),
    (
        "uppercase hex and leading zeros",
        b"hello world",
        b"0B\r\nhello world\r\n000\r\n\r\n",
    ),
    (
        "chunk extensions",
        b"hello world",
        b"b;foo=bar\r\nhello world\r\n0;baz\r\n\r\n",
    ),
    (
        "bare LF line endings",
        b"hello world",
        b"b\nhello world\n0\n",
    ),
    (
        "trailer fields",
        b"hello world",
        b"b\r\nhello world\r\n0\r\nX-Trailer: value\r\n\r\n",
    ),
    (
        "data after terminal chunk is ignored",
        b"hello world",
        b"b\r\nhello world\r\n0\r\n\r\nignored",
    ),
    (
        "CRLF inside chunk data",
        b"\r\n\r\n",
        b"4\r\n\r\n\r\n\r\n0\r\n\r\n",
    ),
    ("empty body", b"", b"0\r\n\r\n"),
];

#[test]
fn testDechunk() {
    for (name, expected, chunked) in VALID {
        let mut dechunker = Dechunker::new();

        assert_eq!(*expected, dechunker.dechunk(chunked).unwrap(), "{name}");
        assert!(dechunker.is_finished(), "{name}");
    }
}

#[test]
fn testDechunkByteByByte() {
    for (name, expected, chunked) in VALID {
        let mut dechunker = Dechunker::new();
        let mut out = Vec::new();

        for byte in chunked.chunks(1) {
            out.extend(dechunker.dechunk(byte).unwrap());
        }

        assert_eq!(*expected, out, "{name}");
        assert!(dechunker.is_finished(), "{name}");
    }
}

#[test]
fn testTruncatedData() {
    let cases: &[(&str, &[u8])] = &[
        ("empty", b""),
        ("partial size", b"b"),
        ("partial data", b"b\r\nhel"),
        ("missing terminal chunk", b"b\r\nhello world\r\n"),
        ("partial terminal chunk", b"b\r\nhello world\r\n0"),
        (
            "unterminated trailer section",
            b"b\r\nhello world\r\n0\r\nx-a: 1\r\n",
        ),
        (
            "partial trailer line",
            b"b\r\nhello world\r\n0\r\nx-a: 1\r\nx-b",
        ),
    ];
    for (name, chunked) in cases {
        let mut dechunker = Dechunker::new();
        dechunker.dechunk(chunked).unwrap();

        assert!(!dechunker.is_finished(), "{name}");
    }
}

#[test]
fn testInvalidData() {
    let oversized = [b"0\r\nx-a: ".as_slice(), &vec![b'a'; 20000], b"\r\n\r\n"].concat();
    let cases: &[(&str, &[u8])] = &[
        ("invalid size", b"x\r\nhello\r\n"),
        ("empty size line", b"\r\nhello\r\n"),
        ("missing LF after size", b"5\rXhello"),
        ("missing line ending after data", b"1\r\naX"),
        ("CR but no LF after data", b"1\r\na\rX"),
        ("size overflow", b"123456789abcdef01\r\n"),
        ("oversized trailer section", &oversized),
    ];
    for (name, chunked) in cases {
        let mut dechunker = Dechunker::new();

        let error = dechunker.dechunk(chunked).unwrap_err();
        assert!(
            error.is_a("Symfony\\Component\\HttpClient\\Exception\\TransportException"),
            "{name}"
        );
    }
}

/// `provideTrailers()`.
fn trailers() -> Vec<(&'static str, PhpArray, &'static [u8])> {
    vec![
        (
            "no trailers",
            PhpArray::new(),
            b"b\r\nhello world\r\n0\r\n\r\n",
        ),
        (
            "one field",
            php_array!["grpc-status" => php_array!["0"]],
            b"b\r\nhello world\r\n0\r\ngrpc-status: 0\r\n\r\n",
        ),
        (
            "names are lowercased, values trimmed",
            php_array!["x-trailer" => php_array!["value"]],
            b"0\r\nX-Trailer:   value  \r\n\r\n",
        ),
        (
            "repeated fields",
            php_array!["x-a" => php_array!["1", "2"], "x-b" => php_array!["3"]],
            b"0\r\nx-a: 1\r\nx-b: 3\r\nx-a: 2\r\n\r\n",
        ),
        (
            "bare LF line endings",
            php_array!["x-a" => php_array!["1"]],
            b"0\nx-a: 1\n\n",
        ),
        (
            "lines after the section are ignored",
            php_array!["x-a" => php_array!["1"]],
            b"0\r\nx-a: 1\r\n\r\nx-b: 2\r\n",
        ),
    ]
}

#[test]
fn testTrailers() {
    for (name, expected, chunked) in trailers() {
        let mut dechunker = Dechunker::new();
        dechunker.dechunk(chunked).unwrap();

        assert_eq!(expected, *dechunker.get_trailers(), "{name}");
    }
}

#[test]
fn testTrailersByteByByte() {
    for (name, expected, chunked) in trailers() {
        let mut dechunker = Dechunker::new();

        for byte in chunked.chunks(1) {
            dechunker.dechunk(byte).unwrap();
        }

        assert_eq!(expected, *dechunker.get_trailers(), "{name}");
    }
}
