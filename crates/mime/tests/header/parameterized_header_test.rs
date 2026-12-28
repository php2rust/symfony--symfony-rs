//! ParameterizedHeaderTest.php at symfony/mime v8.2.2.
//!
//! Upstream: symfony/mime Tests/Header/ParameterizedHeaderTest.php

use php2rs_rustfony_mime::header::{HeaderBody, ParameterizedHeader};

use super::to_string;

const LANG: &str = "en-us";

const NO_PARAMS: [(&str, Option<&str>); 0] = [];

fn header(name: &str, value: impl AsRef<[u8]>) -> ParameterizedHeader {
    ParameterizedHeader::new(name, value, NO_PARAMS).unwrap()
}

fn set(header: &mut ParameterizedHeader, name: &str, value: impl AsRef<[u8]>) {
    header.set_parameters([(name, Some(value))]).unwrap();
}

fn a(count: usize) -> String {
    "a".repeat(count)
}

#[test]
fn testValueIsReturnedVerbatim() {
    assert_eq!(
        b"text/plain",
        header("Content-Type", "text/plain").get_value()
    );
}

#[test]
fn testParametersAreAppended() {
    let mut h = header("Content-Type", "text/plain");
    set(&mut h, "charset", "utf-8");
    assert_eq!(
        "text/plain; charset=utf-8",
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testSpaceInParamResultsInQuotedString() {
    let mut h = header("Content-Type", "attachment");
    set(&mut h, "filename", "my file.txt");
    assert_eq!(
        "attachment; filename=\"my file.txt\"",
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testQuotesAndBackslashesAreEscapedInQuotedString() {
    let mut h = header("Content-Disposition", "attachment");
    set(&mut h, "filename", "my \"file\" \\ 1.txt");
    assert_eq!(
        "attachment; filename=\"my \\\"file\\\" \\\\ 1.txt\"",
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testFormDataResultsInQuotedString() {
    let mut h = header("Content-Disposition", "form-data");
    set(&mut h, "filename", "file.txt");
    assert_eq!(
        "form-data; filename=\"file.txt\"",
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testFormDataUtf8() {
    let mut h = header("Content-Disposition", "form-data");
    set(&mut h, "filename", "déjà%\"\n\r.txt");
    assert_eq!(
        "form-data; filename=\"déjà%%22%0A%0D.txt\"",
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testLongParamsAreBrokenIntoMultipleAttributeStrings() {
    let mut h = header("Content-Disposition", "attachment");
    set(&mut h, "filename", a(180));
    assert_eq!(
        format!(
            "attachment; filename*0*=utf-8''{};\r\n filename*1*={};\r\n filename*2*={}",
            a(60),
            a(60),
            a(60)
        ),
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testEncodedParamDataIncludesCharsetAndLanguage() {
    let mut value = a(20).into_bytes();
    value.push(0x8f);
    value.extend_from_slice(a(10).as_bytes());
    let mut h = header("Content-Disposition", "attachment");
    h.set_charset("iso-8859-1");
    h.set_value("attachment");
    set(&mut h, "filename", value);
    h.set_language(LANG);
    assert_eq!(
        format!(
            "attachment; filename*={}'{LANG}'{}%8F{}",
            h.get_charset(),
            a(20),
            a(10)
        ),
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testMultipleEncodedParamLinesAreFormattedCorrectly() {
    let mut value = a(20).into_bytes();
    value.push(0x8f);
    value.extend_from_slice(a(60).as_bytes());
    let mut h = header("Content-Disposition", "attachment");
    h.set_value("attachment");
    h.set_charset("utf-6");
    set(&mut h, "filename", value);
    h.set_language(LANG);
    assert_eq!(
        format!(
            "attachment; filename*0*={}'{LANG}'{}%8F{};\r\n filename*1*={}",
            h.get_charset(),
            a(20),
            a(23),
            a(37)
        ),
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testToString() {
    let mut h = header("Content-Type", "text/html");
    set(&mut h, "charset", "utf-8");
    assert_eq!(
        "Content-Type: text/html; charset=utf-8",
        to_string(h.to_string())
    );
}

#[test]
fn testValueCanBeEncodedIfNonAscii() {
    let mut h = header("X-Foo", b"fo\x8Fbar");
    h.set_charset("iso-8859-1");
    set(&mut h, "lookslike", "foobar");
    assert_eq!(
        format!(
            "X-Foo: =?{}?Q?fo=8Fbar?=; lookslike=foobar",
            h.get_charset()
        ),
        to_string(h.to_string())
    );
}

#[test]
fn testValueAndParamCanBeEncodedIfNonAscii() {
    let mut h = header("X-Foo", b"fo\x8Fbar");
    h.set_charset("iso-8859-1");
    set(&mut h, "says", b"fo\x8Fbar");
    let charset = h.get_charset().to_owned();
    assert_eq!(
        format!("X-Foo: =?{charset}?Q?fo=8Fbar?=; says*={charset}''fo%8Fbar"),
        to_string(h.to_string())
    );
}

#[test]
fn testParamsAreEncodedIfNonAscii() {
    let mut h = header("X-Foo", "bar");
    h.set_charset("iso-8859-1");
    set(&mut h, "says", b"fo\x8Fbar");
    assert_eq!(
        format!("X-Foo: bar; says*={}''fo%8Fbar", h.get_charset()),
        to_string(h.to_string())
    );
}

#[test]
fn testParamsAreEncodedIfTheyHoldAControlCharacter() {
    let mut h = header("X-Foo", "bar");
    h.set_charset("iso-8859-1");
    set(&mut h, "says", b"fo\x00bar");
    assert_eq!(
        format!("X-Foo: bar; says*={}''fo%00bar", h.get_charset()),
        to_string(h.to_string())
    );
}

#[test]
fn testParamsAreEncodedIfTheyHoldAControlCharacterWithLegacyEncodingEnabled() {
    let mut h = header("Content-Type", "bar");
    h.set_charset("iso-8859-1");
    set(&mut h, "says", b"fo\x00bar");
    assert_eq!(
        format!(
            "Content-Type: bar; says=\"=?{}?Q?fo=00bar?=\"",
            h.get_charset()
        ),
        to_string(h.to_string())
    );
}

#[test]
fn testParamsAreEncodedWithLegacyEncodingEnabled() {
    let mut h = header("Content-Type", "bar");
    h.set_charset("iso-8859-1");
    set(&mut h, "says", b"fo\x8Fbar");
    assert_eq!(
        format!(
            "Content-Type: bar; says=\"=?{}?Q?fo=8Fbar?=\"",
            h.get_charset()
        ),
        to_string(h.to_string())
    );
}

#[test]
fn testLanguageInformationAppearsInEncodedWords() {
    let mut h = header("X-Foo", b"fo\x8Fbar");
    h.set_charset("iso-8859-1");
    h.set_language("en");
    set(&mut h, "says", b"fo\x8Fbar");
    let charset = h.get_charset().to_owned();
    assert_eq!(
        format!("X-Foo: =?{charset}*en?Q?fo=8Fbar?=; says*={charset}'en'fo%8Fbar"),
        to_string(h.to_string())
    );
}

#[test]
fn testSetBody() {
    let mut h = header("Content-Type", "text/html");
    h.set_body(HeaderBody::Text(b"text/plain".to_vec()))
        .unwrap();
    assert_eq!(b"text/plain", h.get_value());
}

#[test]
fn testGetBody() {
    let h = header("Content-Type", "text/plain");
    assert_eq!(HeaderBody::Text(b"text/plain".to_vec()), h.get_body());
}

#[test]
fn testSetParameter() {
    let mut h = header("Content-Type", "text/html");
    h.set_parameters([("charset", Some("utf-8")), ("delsp", Some("yes"))])
        .unwrap();
    h.set_parameter("delsp", Some(b"no")).unwrap();
    assert_eq!(
        [
            ("charset".to_owned(), Some(b"utf-8".to_vec())),
            ("delsp".to_owned(), Some(b"no".to_vec()))
        ],
        h.get_parameters()
    );
}

#[test]
fn testGetParameter() {
    let mut h = header("Content-Type", "text/html");
    h.set_parameters([("charset", Some("utf-8")), ("delsp", Some("yes"))])
        .unwrap();
    assert_eq!(b"utf-8".to_vec(), h.get_parameter("charset"));
}

/// `provideInvalidParameterNames()`.
const INVALID_PARAMETER_NAMES: [(&str, &str); 7] = [
    ("CRLF injection", "name\r\nX-Injected: bar"),
    ("LF only", "name\nX-Injected: bar"),
    ("CR only", "name\rX-Injected: bar"),
    ("space", "my param"),
    ("semicolon", "na;me"),
    ("equals", "na=me"),
    ("quote", "na\"me"),
];

fn assert_rfc_compliance(result: php2rs_rustfony_mime::Result<impl std::fmt::Debug>, case: &str) {
    let error = result.unwrap_err();
    assert!(
        error.is_a("Symfony\\Component\\Mime\\Exception\\RfcComplianceException"),
        "{case}"
    );
}

#[test]
fn testConstructorRejectsInvalidParameterName() {
    for (case, name) in INVALID_PARAMETER_NAMES {
        assert_rfc_compliance(
            ParameterizedHeader::new("Content-Type", "text/plain", [(name, Some("value"))]),
            case,
        );
    }
}

#[test]
fn testSetParameterRejectsInvalidParameterName() {
    for (case, name) in INVALID_PARAMETER_NAMES {
        let mut h = header("Content-Type", "text/plain");
        assert_rfc_compliance(h.set_parameter(name, Some(b"value")), case);
    }
}

#[test]
fn testSetParametersRejectsInvalidParameterName() {
    for (case, name) in INVALID_PARAMETER_NAMES {
        let mut h = header("Content-Type", "text/plain");
        assert_rfc_compliance(h.set_parameters([(name, Some("value"))]), case);
    }
}
