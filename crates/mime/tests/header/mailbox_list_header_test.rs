//! MailboxListHeaderTest.php at symfony/mime v8.1.10.
//!
//! Upstream: symfony/mime Tests/Header/MailboxListHeaderTest.php

use symfony_mime::Address;
use symfony_mime::header::{HeaderBody, MailboxListHeader};

use super::{text, to_string};

fn address(address: &str, name: impl AsRef<[u8]>) -> Address {
    Address::new(address, name).unwrap()
}

fn header(name: &str, addresses: Vec<Address>) -> MailboxListHeader {
    MailboxListHeader::new(name, addresses).unwrap()
}

fn strings(header: &MailboxListHeader) -> Vec<String> {
    header
        .get_address_strings()
        .unwrap()
        .iter()
        .map(text)
        .collect()
}

#[test]
fn testMailboxIsSetForAddress() {
    let h = header("From", vec![address("chris@swiftmailer.org", "")]);
    assert_eq!(vec!["chris@swiftmailer.org"], strings(&h));
}

#[test]
fn testMailboxIsRenderedForNameAddress() {
    let h = header(
        "From",
        vec![address("chris@swiftmailer.org", "Chris Corbyn")],
    );
    assert_eq!(vec!["Chris Corbyn <chris@swiftmailer.org>"], strings(&h));
}

#[test]
fn testAddressCanBeReturnedForAddress() {
    let addresses = vec![address("chris@swiftmailer.org", "")];
    let h = header("From", addresses.clone());
    assert_eq!(addresses, h.get_addresses());
}

#[test]
fn testQuotesInNameAreQuoted() {
    let h = header(
        "From",
        vec![address("chris@swiftmailer.org", "Chris Corbyn, \"DHE\"")],
    );
    assert_eq!(
        vec!["\"Chris Corbyn, \\\"DHE\\\"\" <chris@swiftmailer.org>"],
        strings(&h)
    );
}

#[test]
fn testEscapeCharsInNameAreQuoted() {
    let h = header(
        "From",
        vec![address(
            "chris@swiftmailer.org",
            "Chris Corbyn, \\escaped\\",
        )],
    );
    assert_eq!(
        vec!["\"Chris Corbyn, \\\\escaped\\\\\" <chris@swiftmailer.org>"],
        strings(&h)
    );
}

#[test]
fn testParenthesesInNameAreQuoted() {
    let h = header("From", vec![address("j.doe@example.com", "J Doe (ACME)")]);
    assert_eq!(vec!["\"J Doe (ACME)\" <j.doe@example.com>"], strings(&h));
}

#[test]
fn testUtf8CharsInDomainAreIdnEncoded() {
    let h = header(
        "From",
        vec![address("chris@swïftmailer.org", "Chris Corbyn")],
    );
    assert_eq!(
        vec!["Chris Corbyn <chris@xn--swftmailer-78a.org>"],
        strings(&h)
    );
}

#[test]
fn testUtf8CharsInLocalPart() {
    let h = header(
        "From",
        vec![address("chrïs@swiftmailer.org", "Chris Corbyn")],
    );
    assert_eq!(vec!["Chris Corbyn <chrïs@swiftmailer.org>"], strings(&h));
}

#[test]
fn testGetMailboxesReturnsNameValuePairs() {
    let addresses = vec![address("chris@swiftmailer.org", "Chris Corbyn, DHE")];
    let h = header("From", addresses.clone());
    assert_eq!(addresses, h.get_addresses());
}

#[test]
fn testMultipleAddressesAsMailboxStrings() {
    let h = header(
        "From",
        vec![
            address("chris@swiftmailer.org", ""),
            address("mark@swiftmailer.org", ""),
        ],
    );
    assert_eq!(
        vec!["chris@swiftmailer.org", "mark@swiftmailer.org"],
        strings(&h)
    );
}

#[test]
fn testNameIsEncodedIfNonAscii() {
    let mut h = header(
        "From",
        vec![address("chris@swiftmailer.org", b"Chris C\x8Frbyn")],
    );
    h.set_charset("iso-8859-1");
    assert_eq!(
        format!(
            "Chris =?{}?Q?C=8Frbyn?= <chris@swiftmailer.org>",
            h.get_charset()
        ),
        strings(&h)[0]
    );
}

#[test]
fn testEncodingLineLengthCalculations() {
    let mut h = header(
        "From",
        vec![address("chris@swiftmailer.org", b"Chris C\x8Frbyn")],
    );
    h.set_charset("iso-8859-1");
    assert_eq!(
        format!(
            "Chris =?{}?Q?C=8Frbyn?= <chris@swiftmailer.org>",
            h.get_charset()
        ),
        strings(&h)[0]
    );
}

#[test]
fn testGetValueReturnsMailboxStringValue() {
    let h = header(
        "From",
        vec![address("chris@swiftmailer.org", "Chris Corbyn")],
    );
    assert_eq!(
        "Chris Corbyn <chris@swiftmailer.org>",
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testGetValueReturnsMailboxStringValueForMultipleMailboxes() {
    let h = header(
        "From",
        vec![
            address("chris@swiftmailer.org", "Chris Corbyn"),
            address("mark@swiftmailer.org", "Mark Corbyn"),
        ],
    );
    assert_eq!(
        "Chris Corbyn <chris@swiftmailer.org>, Mark Corbyn <mark@swiftmailer.org>",
        to_string(h.get_body_as_string())
    );
}

#[test]
fn testSetBody() {
    let mut h = header("From", vec![]);
    let addresses = vec![address("chris@swiftmailer.org", "")];
    h.set_body(HeaderBody::Addresses(addresses.clone()))
        .unwrap();
    assert_eq!(addresses, h.get_addresses());
}

#[test]
fn testGetBody() {
    let addresses = vec![address("chris@swiftmailer.org", "")];
    let h = header("From", addresses.clone());
    assert_eq!(HeaderBody::Addresses(addresses), h.get_body());
}

#[test]
fn testToString() {
    let h = header(
        "From",
        vec![
            address("chris@example.org", "Chris Corbyn"),
            address("mark@example.org", "Mark Corbyn"),
        ],
    );
    assert_eq!(
        "From: Chris Corbyn <chris@example.org>, Mark Corbyn <mark@example.org>",
        to_string(h.to_string())
    );
}

#[test]
fn testToStringNeverEmitsControlCharactersFromTheName() {
    let h = header("To", vec![address("chris@example.org", "Chris\x00Corbyn")]);
    assert_eq!(
        "To: ChrisCorbyn <chris@example.org>",
        to_string(h.to_string())
    );
}

#[test]
fn testZeroDisplayName() {
    let header = header(
        "From",
        vec![
            address("chris@swiftmailer.org", "0"),
            address("mark@swiftmailer.org", ""),
        ],
    );
    assert_eq!(
        vec!["0 <chris@swiftmailer.org>", "mark@swiftmailer.org"],
        strings(&header)
    );
}

#[test]
fn testBackslashIsEncodedInNonAsciiName() {
    let header = header(
        "To",
        vec![
            address("jorg@example.com", "Jörg CORP\\schmidt"),
            address("fabien@example.com", "Fabïen \\"),
        ],
    );
    assert_eq!(
        vec![
            "=?utf-8?Q?J=C3=B6rg_CORP=5Cschmidt?= <jorg@example.com>",
            "=?utf-8?Q?Fab=C3=AFen_=5C?= <fabien@example.com>"
        ],
        strings(&header)
    );
}
