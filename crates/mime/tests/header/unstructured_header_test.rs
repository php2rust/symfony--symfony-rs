//! UnstructuredHeaderTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Header/UnstructuredHeaderTest.php

use std::time::{Duration, Instant};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_rustfony_mime::header::{HeaderBody, UnstructuredHeader};

use super::{text, to_string};

fn header(name: &str, value: impl AsRef<[u8]>) -> UnstructuredHeader {
    UnstructuredHeader::new(name, value).unwrap()
}

fn assert_matches(pattern: &str, subject: &[u8]) {
    let pcre = Pcre::new(pattern.as_bytes()).unwrap();
    assert!(
        pcre.is_match(subject).unwrap(),
        "{pattern} on {}",
        text(subject)
    );
}

#[test]
fn testGetNameReturnsNameVerbatim() {
    assert_eq!("Subject", header("Subject", "").get_name());
}

#[test]
fn testGetValueReturnsValueVerbatim() {
    assert_eq!(b"Test", header("Subject", "Test").get_value());
}

#[test]
fn testBasicStructureIsKeyValuePair() {
    assert_eq!(
        "Subject: Test",
        to_string(header("Subject", "Test").to_string())
    );
}

#[test]
fn testLongHeadersAreFoldedAtWordBoundary() {
    let value = "The quick brown fox jumped over the fence, he was a very very scary brown fox with a bushy tail";
    let header = header("X-Custom-Header", value);
    assert_eq!(
        "X-Custom-Header: The quick brown fox jumped over the fence, he was a very\r\n very scary brown fox with a bushy tail",
        to_string(header.to_string()),
        "The header should have been folded at 76th char"
    );
}

#[test]
fn testPrintableAsciiOnlyAppearsInHeaders() {
    let header = header("X-Test", [0x8f]);
    assert_matches(
        "~^[^:\\x00-\\x20\\x80-\\xFF]+: [^\\x80-\\xFF\\r\\n]+$~s",
        &header.to_string().unwrap(),
    );
}

#[test]
fn testEncodedWordsFollowGeneralStructure() {
    let header = header("X-Test", [0x8f]);
    assert_matches(
        "~^X-Test: \\=?.*?\\?.*?\\?.*?\\?=$~s",
        &header.to_string().unwrap(),
    );
}

#[test]
fn testEncodedWordIncludesCharsetAndEncodingMethodAndText() {
    let mut header = header("X-Test", [0x8f]);
    header.set_charset("iso-8859-1");
    assert_eq!(
        format!("X-Test: =?{}?Q?=8F?=", header.get_charset()),
        to_string(header.to_string())
    );
}

#[test]
fn testEncodedWordsAreUsedToEncodedNonPrintableAscii() {
    // SPACE and TAB permitted
    for byte in (0x00..=0x08).chain(0x0a..=0x1f).chain([0x7f]) {
        let mut header = header("X-A", [byte]);
        header.set_charset("iso-8859-1");
        assert_eq!(
            format!("X-A: =?{}?Q?={byte:02X}?=", header.get_charset()),
            to_string(header.to_string()),
            "Non-printable ascii should be encoded"
        );
    }
}

#[test]
fn testEncodedWordsAreUsedToEncode8BitOctets() {
    for byte in 0x80..=0xff_u8 {
        let mut header = header("X-A", [byte]);
        header.set_charset("iso-8859-1");
        assert_eq!(
            format!("X-A: =?{}?Q?={byte:02X}?=", header.get_charset()),
            to_string(header.to_string()),
            "8-bit octets should be encoded"
        );
    }
}

#[test]
fn testEncodedWordsAreNoMoreThan75CharsPerLine() {
    let mut header = header("X-Test", [0x8f]);
    header.set_charset("iso-8859-1");
    assert_eq!(
        format!("X-Test: =?{}?Q?=8F?=", header.get_charset()),
        to_string(header.to_string())
    );
}

#[test]
fn testFWSPIsUsedWhenEncoderReturnsMultipleLines() {
    let mut value = vec![0x8f];
    value.extend_from_slice(b"line_one_here\r\nline_two_here");
    let mut header = header("X-Test", value);
    header.set_charset("iso-8859-1");
    let charset = header.get_charset().to_owned();
    assert_eq!(
        format!(
            "X-Test: =?{charset}?Q?=8Fline=5Fone=5Fhere?=\r\n =?{charset}?Q?line=5Ftwo=5Fhere?="
        ),
        to_string(header.to_string())
    );
}

#[test]
fn testAdjacentWordsAreEncodedTogether() {
    let word: &[u8] = b"w\x8Frd";
    let mut value = b"start ".to_vec();
    value.extend_from_slice(word);
    value.push(b' ');
    value.extend_from_slice(word);
    value.extend_from_slice(b" then ");
    value.extend_from_slice(word);
    let mut header = header("X-Test", value);
    header.set_charset("iso-8859-1");
    let charset = header.get_charset().to_owned();
    assert_eq!(
        format!("X-Test: start =?{charset}?Q?w=8Frd_w=8Frd?= then =?{charset}?Q?w=8Frd?="),
        to_string(header.to_string()),
        "Adjacent encoded words should appear grouped with WSP encoded"
    );
}

#[test]
fn testWhitespaceRunsBetweenEncodedWordsAreEncodedTogether() {
    let header = header("Subject", "Fabïen  Pötencier  Länge");
    assert_eq!(
        "=?utf-8?Q?Fab=C3=AFen__P=C3=B6tencier__L=C3=A4nge?=",
        to_string(header.get_body_as_string())
    );

    let header = self::header("Subject", "Fabïen \t Pötencier");
    assert_eq!(
        "=?utf-8?Q?Fab=C3=AFen_=09_P=C3=B6tencier?=",
        to_string(header.get_body_as_string())
    );
}

#[test]
fn testLanguageInformationAppearsInEncodedWords() {
    let mut header = header("Subject", b"fo\x8Fbar");
    header.set_language("en");
    header.set_charset("iso-8859-1");
    assert_eq!(
        "Subject: =?iso-8859-1*en?Q?fo=8Fbar?=",
        to_string(header.to_string())
    );
}

#[test]
fn testSetBody() {
    let mut header = header("X-Test", "");
    header.set_body(HeaderBody::Text(b"test".to_vec())).unwrap();
    assert_eq!(b"test", header.get_value());
}

#[test]
fn testGetBody() {
    let header = header("Subject", "test");
    assert_eq!(HeaderBody::Text(b"test".to_vec()), header.get_body());
}

#[test]
fn testInvalidNameIsRejected() {
    for name in [
        "",
        "X-A\r\nX-Injected: value",
        "X-A\nX-Injected: value",
        "X-A\rX-Injected: value",
        "X-A: value\r\nX-Injected",
        "X A",
        "X-A\t",
        "X-\x00A",
        "X-\x7fA",
        "X-\u{e9}",
    ] {
        let error = UnstructuredHeader::new(name, "value").unwrap_err();
        assert!(
            error.is_a("Symfony\\Component\\Mime\\Exception\\RfcComplianceException"),
            "{name:?}"
        );
    }
}

#[test]
fn testValidNamesAreAccepted() {
    for name in [
        "Subject",
        "X-Custom-Header",
        "x-lower",
        "!#$%&'*+-.^_`|~",
        "Header-With-Digits-123",
        "h:X-Mailgun-Tag",
        "o:tag",
        "v:my-var",
    ] {
        assert_eq!(name, header(name, "value").get_name());
    }
}

/// The body of a `Subject`, which takes less than a second.
fn quick_body(value: &str) -> Vec<u8> {
    let header = header("Subject", value);
    let start = Instant::now();
    let body = header.get_body_as_string().unwrap();
    assert!(start.elapsed() < Duration::from_secs(1));
    body
}

#[test]
fn testManyEncodedWordsSeparatedByWhitespaceAreMerged() {
    let encoded_word = "=?utf-8?Q?=C3=A9__=C3=A9?=";
    let body = quick_body(&format!("é  é{}", " a é  é".repeat(16383)));
    assert_eq!(
        format!(
            "{encoded_word}{}",
            format!(" a {encoded_word}").repeat(16383)
        )
        .into_bytes(),
        body
    );
}

#[test]
fn testLongWhitespaceRunsAreKept() {
    let value = format!("a{}b", " ".repeat(20_000));
    assert_eq!(value.as_bytes(), quick_body(&value));
}

#[test]
fn testManyWordsWithoutLineLengthLimit() {
    let render = |words: usize| {
        let value = vec!["a"; words].join(" ");
        let mut header = header("Subject", &value);
        header.set_max_line_length(i64::MAX);
        let start = Instant::now();
        let string = to_string(header.to_string());
        (start.elapsed(), value, string)
    };
    let (short_duration, ..) = render(25_600);
    let (duration, value, string) = render(256_000);

    // Ten times more words should take about ten times longer, not a hundred
    assert!(duration < Duration::from_secs(1) || duration < 25 * short_duration);
    assert_eq!(format!("Subject: {value}"), string);
}
