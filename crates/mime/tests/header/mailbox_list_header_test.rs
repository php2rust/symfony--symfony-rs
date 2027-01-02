//! MailboxListHeaderTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Header/MailboxListHeaderTest.php

use php2rs_rustfony_mime::group::AddressListArg;
use php2rs_rustfony_mime::header::{Header, HeaderBody, MailboxListHeader};
use php2rs_rustfony_mime::{Address, AddressListEntry, Group};
use rstest::rstest;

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

fn group(name: &str, addresses: &[Address]) -> Group {
    Group::new(name, addresses.iter().cloned()).unwrap()
}

/// `$header->toString()`.
fn rendered(header: MailboxListHeader) -> String {
    to_string(Header::from(header).to_string())
}

fn list(name: &str, entries: Vec<AddressListEntry>) -> MailboxListHeader {
    MailboxListHeader::new(name, entries).unwrap()
}

#[test]
fn testToStringWithAGroup() {
    let friends = group(
        "Friends",
        &[
            address("chris@example.org", ""),
            address("mark@example.org", "Mark Corbyn"),
        ],
    );
    assert_eq!(
        "To: Friends: chris@example.org, Mark Corbyn <mark@example.org>;",
        rendered(list("To", vec![friends.into()]))
    );
}

#[test]
fn testToStringWithAnEmptyGroup() {
    let undisclosed = group("undisclosed-recipients", &[]);
    assert_eq!(
        "To: undisclosed-recipients:;",
        rendered(list("To", vec![undisclosed.into()]))
    );
}

#[test]
fn testToStringWithAGroupAndAMailbox() {
    let friends = group("Friends", &[address("mark@example.org", "")]);
    assert_eq!(
        "To: chris@example.org, Friends: mark@example.org;",
        rendered(list(
            "To",
            vec![address("chris@example.org", "").into(), friends.into()]
        ))
    );
}

#[test]
fn testGroupNameIsEncodedIfNonAscii() {
    let group = group("Câlins", &[address("chris@example.org", "")]);
    assert_eq!(
        "To: =?utf-8?Q?C=C3=A2lins?=: chris@example.org;",
        rendered(list("To", vec![group.into()]))
    );
}

#[test]
fn testGroupNameIsQuotedIfItHasSpecials() {
    let group = group("a:b;c", &[address("chris@example.org", "")]);
    assert_eq!(
        "To: \"a:b;c\": chris@example.org;",
        rendered(list("To", vec![group.into()]))
    );
}

#[test]
fn testGetAddressesFlattensGroups() {
    let chris = address("chris@example.org", "");
    let mark = address("mark@example.org", "");
    let entries: Vec<AddressListEntry> = vec![
        chris.clone().into(),
        group("Friends", std::slice::from_ref(&mark)).into(),
        group("undisclosed-recipients", &[]).into(),
    ];
    let h = list("To", entries.clone());

    assert_eq!(vec![chris.clone(), mark.clone()], h.get_addresses());
    assert_eq!(HeaderBody::Addresses(vec![chris, mark]), h.get_body());
    assert_eq!(entries, h.get_address_list());
}

#[test]
fn testCreateAddressList() {
    let mark = address("mark@example.org", "");
    let friends = group("Friends", &[]);
    let created = MailboxListHeader::create_address_list([
        AddressListArg::from("chris@example.org"),
        mark.clone().into(),
        friends.clone().into(),
    ])
    .unwrap();

    let expected: Vec<AddressListEntry> = vec![
        address("chris@example.org", "").into(),
        mark.into(),
        friends.into(),
    ];
    assert_eq!(expected, created);
}

#[test]
fn testAddAddressAcceptsAGroup() {
    let chris = address("chris@example.org", "");
    let group = group("Friends", &[address("mark@example.org", "")]);
    let mut h = list("To", vec![]);
    h.add_address(chris.clone());
    h.add_address(group.clone());

    let expected: Vec<AddressListEntry> = vec![chris.into(), group.into()];
    assert_eq!(expected, h.get_address_list());
}

#[rstest]
#[case::in_the_middle(r#"Jane "JD" Doe"#, r#""Jane \"JD\" Doe""#)]
#[case::at_the_end(r#"Restaurant "Adler""#, r#""Restaurant \"Adler\"""#)]
#[case::at_the_start(r#""Adler" Restaurant"#, r#""\"Adler\" Restaurant""#)]
#[case::at_both_ends(r#""Adler" and "Krone""#, r#""\"Adler\" and \"Krone\"""#)]
fn testQuotedPartsOfNameAreKept(#[case] name: &str, #[case] expected: &str) {
    let h = header("From", vec![address("jane@example.com", name)]);
    assert_eq!(vec![format!("{expected} <jane@example.com>")], strings(&h));
}

#[test]
fn testFullyQuotedNameIsNotQuotedAgain() {
    let h = header("From", vec![address("jane@example.com", "\"Doe, Jane\"")]);
    assert_eq!(vec!["\"Doe, Jane\" <jane@example.com>"], strings(&h));
}
