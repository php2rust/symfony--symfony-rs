//! HeadersTest.php at symfony/mime v8.2.3. `assertInstanceOf()` is a
//! match on the `Header` variant.
//!
//! Upstream: symfony/mime Tests/Header/HeadersTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_mime::group::AddressListArg;
use php2rs_rustfony_mime::header::{
    Header, HeaderBody, HeaderType, Headers, IdentificationHeader, MailboxListHeader,
    UnstructuredHeader,
};
use php2rs_rustfony_mime::{Address, AddressListEntry, Group};

use super::{text, to_string};

const NO_PARAMS: [(&str, Option<&str>); 0] = [];

fn address(address: &str) -> Address {
    Address::new(address, "").unwrap()
}

fn id_header(name: &str, id: &str) -> Header {
    IdentificationHeader::new(name, [id]).unwrap().into()
}

fn text_header(name: &str, value: &str) -> Header {
    UnstructuredHeader::new(name, value).unwrap().into()
}

fn is_logic_exception(error: &php2rs_rustfony_mime::Error) -> bool {
    error.is_a("LogicException")
}

#[test]
fn testAddMailboxListHeaderDelegatesToFactory() {
    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header("From", ["person@domain"])
        .unwrap();
    assert!(headers.get("From").is_some());
}

fn address_list(headers: &Headers, name: &str) -> Vec<AddressListEntry> {
    let Some(Header::MailboxList(header)) = headers.get(name) else {
        panic!("no MailboxListHeader {name}");
    };
    header.get_address_list().to_vec()
}

#[test]
fn testAddMailboxListHeaderTakesGroupsAndStrings() {
    let board = Group::new("Board", ["chair@example.com"]).unwrap();
    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header(
            "To",
            [
                AddressListArg::from(board.clone()),
                "observer@example.com".into(),
            ],
        )
        .unwrap();

    let expected: Vec<AddressListEntry> =
        vec![board.into(), address("observer@example.com").into()];
    assert_eq!(expected, address_list(&headers, "To"));
    assert_eq!(
        "To: Board: chair@example.com;, observer@example.com",
        text(headers.get("To").unwrap().to_string().unwrap())
    );
}

#[test]
fn testAddHeaderTakesAGroup() {
    let group = Group::empty("undisclosed-recipients").unwrap();
    let mut headers = Headers::default();
    headers.add_header("To", group.clone()).unwrap();

    assert_eq!(
        vec![AddressListEntry::from(group)],
        address_list(&headers, "To")
    );
}

#[test]
fn testAddDateHeaderDelegatesToFactory() {
    let mut headers = Headers::default();
    headers
        .add_date_header("Date", DateTimeImmutable::now())
        .unwrap();
    assert!(headers.get("Date").is_some());
}

#[test]
fn testAddTextHeaderDelegatesToFactory() {
    let mut headers = Headers::default();
    headers.add_text_header("Subject", "some text").unwrap();
    assert!(headers.get("Subject").is_some());
}

#[test]
fn testAddParameterizedHeaderDelegatesToFactory() {
    let mut headers = Headers::default();
    headers
        .add_parameterized_header("Content-Type", "text/plain", [("charset", Some("utf-8"))])
        .unwrap();
    assert!(headers.get("Content-Type").is_some());
}

#[test]
fn testAddIdHeaderDelegatesToFactory() {
    let mut headers = Headers::default();
    headers.add_id_header("Message-ID", ["some@id"]).unwrap();
    assert!(headers.get("Message-ID").is_some());
}

#[test]
fn testAddPathHeaderDelegatesToFactory() {
    let mut headers = Headers::default();
    headers.add_path_header("Return-Path", "some@path").unwrap();
    assert!(headers.get("Return-Path").is_some());
}

#[test]
fn testAddHeader() {
    let mut headers = Headers::default();
    let now = DateTimeImmutable::now();
    headers
        .add_header("from", vec!["from@example.com"])
        .unwrap();
    headers.add_header("reply-to", "reply@example.com").unwrap();
    headers
        .add_header("return-path", "return@example.com")
        .unwrap();
    headers.add_header("foo", "bar").unwrap();
    headers.add_header("date", now.clone()).unwrap();
    headers.add_header("message-id", "id@id").unwrap();

    let from = headers.get("from").unwrap();
    assert!(matches!(from, Header::MailboxList(_)));
    assert_eq!(
        HeaderBody::Addresses(vec![address("from@example.com")]),
        from.get_body()
    );

    let reply_to = headers.get("reply-to").unwrap();
    assert!(matches!(reply_to, Header::MailboxList(_)));
    assert_eq!(
        HeaderBody::Addresses(vec![address("reply@example.com")]),
        reply_to.get_body()
    );

    let return_path = headers.get("return-path").unwrap();
    assert!(matches!(return_path, Header::Path(_)));
    assert_eq!(
        HeaderBody::Address(address("return@example.com")),
        return_path.get_body()
    );

    let foo = headers.get("foo").unwrap();
    assert!(matches!(foo, Header::Unstructured(_)));
    assert_eq!(HeaderBody::Text(b"bar".to_vec()), foo.get_body());

    let date = headers.get("date").unwrap();
    assert!(matches!(date, Header::Date(_)));
    assert_eq!(HeaderBody::Date(now), date.get_body());

    let message_id = headers.get("message-id").unwrap();
    assert!(matches!(message_id, Header::Identification(_)));
    assert_eq!(
        HeaderBody::Ids(vec![b"id@id".to_vec()]),
        message_id.get_body()
    );
}

#[test]
fn testHasReturnsFalseWhenNoHeaders() {
    assert!(!Headers::default().has("Some-Header"));
}

#[test]
fn testAddedMailboxListHeaderIsSeenByHas() {
    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header("From", ["person@domain"])
        .unwrap();
    assert!(headers.has("From"));
}

#[test]
fn testAddedDateHeaderIsSeenByHas() {
    let mut headers = Headers::default();
    headers
        .add_date_header("Date", DateTimeImmutable::now())
        .unwrap();
    assert!(headers.has("Date"));
}

#[test]
fn testAddedTextHeaderIsSeenByHas() {
    let mut headers = Headers::default();
    headers.add_text_header("Subject", "some text").unwrap();
    assert!(headers.has("Subject"));
}

#[test]
fn testAddedParameterizedHeaderIsSeenByHas() {
    let mut headers = Headers::default();
    headers
        .add_parameterized_header("Content-Type", "text/plain", [("charset", Some("utf-8"))])
        .unwrap();
    assert!(headers.has("Content-Type"));
}

#[test]
fn testAddedIdHeaderIsSeenByHas() {
    let mut headers = Headers::default();
    headers.add_id_header("Message-ID", ["some@id"]).unwrap();
    assert!(headers.has("Message-ID"));
}

#[test]
fn testAddedPathHeaderIsSeenByHas() {
    let mut headers = Headers::default();
    headers.add_path_header("Return-Path", "some@path").unwrap();
    assert!(headers.has("Return-Path"));
}

#[test]
fn testNewlySetHeaderIsSeenByHas() {
    let mut headers = Headers::default();
    headers.add(text_header("X-Foo", "bar")).unwrap();
    assert!(headers.has("X-Foo"));
}

#[test]
fn testHasCanDistinguishMultipleHeaders() {
    let mut headers = Headers::default();
    headers.add_text_header("X-Test", "some@id").unwrap();
    headers.add_text_header("X-Test", "other@id").unwrap();
    assert!(headers.has("X-Test"));
}

#[test]
fn testGet() {
    let header = id_header("Message-ID", "some@id");
    let mut headers = Headers::default();
    headers.add_id_header("Message-ID", ["some@id"]).unwrap();
    assert_eq!(
        text(header.to_string().unwrap()),
        to_string(headers.get("Message-ID").unwrap().to_string())
    );
}

#[test]
fn testGetReturnsNullIfHeaderNotSet() {
    assert!(Headers::default().get("Message-ID").is_none());
}

#[test]
fn testAllReturnsAllHeadersMatchingName() {
    let expected = vec![
        text_header("X-Test", "some@id"),
        text_header("X-Test", "other@id"),
        text_header("X-Test", "more@id"),
    ];
    let mut headers = Headers::default();
    headers.add_text_header("X-Test", "some@id").unwrap();
    headers.add_text_header("X-Test", "other@id").unwrap();
    headers.add_text_header("X-Test", "more@id").unwrap();
    assert_eq!(
        expected,
        headers.all_named("X-Test").cloned().collect::<Vec<_>>()
    );
}

#[test]
fn testAllReturnsAllHeadersIfNoArguments() {
    let expected: Vec<(&str, Header)> = vec![
        ("message-id", id_header("Message-ID", "some@id")),
        ("subject", text_header("Subject", "thing")),
        (
            "to",
            MailboxListHeader::new("To", vec![address("person@example.org")])
                .unwrap()
                .into(),
        ),
    ];
    let mut headers = Headers::default();
    headers.add_id_header("Message-ID", ["some@id"]).unwrap();
    headers.add_text_header("Subject", "thing").unwrap();
    headers
        .add_mailbox_list_header("To", [address("person@example.org")])
        .unwrap();
    assert_eq!(
        expected,
        headers
            .all()
            .map(|(k, h)| (k, h.clone()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn testAllReturnsEmptyArrayIfNoneSet() {
    assert_eq!(0, Headers::default().all_named("Received").count());
}

#[test]
fn testRemoveRemovesAllHeadersWithName() {
    let mut headers = Headers::default();
    headers.add_id_header("X-Test", ["some@id"]).unwrap();
    headers.add_id_header("X-Test", ["other@id"]).unwrap();
    headers.remove("X-Test");
    assert!(!headers.has("X-Test"));
    assert!(!headers.has("X-Test"));
}

#[test]
fn testHasIsNotCaseSensitive() {
    let mut headers = Headers::default();
    headers.add_id_header("Message-ID", ["some@id"]).unwrap();
    assert!(headers.has("message-id"));
}

#[test]
fn testGetIsNotCaseSensitive() {
    let header = id_header("Message-ID", "some@id");
    let mut headers = Headers::default();
    headers.add_id_header("Message-ID", ["some@id"]).unwrap();
    assert_eq!(Some(&header), headers.get("message-id"));
}

#[test]
fn testAllIsNotCaseSensitive() {
    let header = id_header("Message-ID", "some@id");
    let mut headers = Headers::default();
    headers.add_id_header("Message-ID", ["some@id"]).unwrap();
    assert_eq!(
        vec![header],
        headers.all_named("message-id").cloned().collect::<Vec<_>>()
    );
}

#[test]
fn testRemoveIsNotCaseSensitive() {
    let mut headers = Headers::default();
    headers.add_id_header("Message-ID", ["some@id"]).unwrap();
    headers.remove("message-id");
    assert!(!headers.has("Message-ID"));
}

#[test]
fn testAddHeaderIsNotCaseSensitive() {
    let mut headers = Headers::default();
    headers
        .add_header("From", vec!["from@example.com"])
        .unwrap();
    let from = headers.get("from").unwrap();
    assert!(matches!(from, Header::MailboxList(_)));
    assert_eq!(
        HeaderBody::Addresses(vec![address("from@example.com")]),
        from.get_body()
    );
}

#[test]
fn testIsUniqueHeaderIsNotCaseSensitive() {
    assert!(Headers::is_unique_header("From"));
}

#[test]
fn testToStringJoinsHeadersTogether() {
    let mut headers = Headers::default();
    headers.add_text_header("Foo", "bar").unwrap();
    headers.add_text_header("Zip", "buttons").unwrap();
    assert_eq!(
        "Foo: bar\r\nZip: buttons\r\n",
        to_string(headers.to_string())
    );
}

#[test]
fn testHeadersWithoutBodiesAreNotDisplayed() {
    let mut headers = Headers::default();
    headers.add_text_header("Foo", "bar").unwrap();
    headers.add_text_header("Zip", "").unwrap();
    assert_eq!("Foo: bar\r\n", to_string(headers.to_string()));
}

#[test]
fn testToArray() {
    let mut headers = Headers::default();
    headers.add_id_header("Message-ID", ["some@id"]).unwrap();
    let mut value = "a".repeat(60).into_bytes();
    value.push(0x8f);
    headers.add_text_header("Foo", value).unwrap();
    assert_eq!(
        vec![
            "Message-ID: <some@id>".to_owned(),
            "Foo: =?utf-8?Q?aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa?=\r\n =?utf-8?Q?aaaa?="
                .to_owned(),
        ],
        headers.to_array().unwrap().iter().map(text).collect::<Vec<_>>()
    );
}

#[test]
fn testInReplyToAcceptsNonIdentifierValues() {
    let mut headers = Headers::default();
    headers.add_text_header("In-Reply-To", "foobar").unwrap();
    assert_eq!(
        HeaderBody::Text(b"foobar".to_vec()),
        headers.get("In-Reply-To").unwrap().get_body()
    );
}

#[test]
fn testInReplyToAcceptsIdentifierValues() {
    let mut headers = Headers::default();
    headers
        .add_id_header("In-Reply-To", ["foo@bar.com"])
        .unwrap();
    assert_eq!(
        "<foo@bar.com>",
        to_string(headers.get("In-Reply-To").unwrap().get_body_as_string())
    );
}

#[test]
fn testReferencesAcceptsNonIdentifierValues() {
    let mut headers = Headers::default();
    headers.add_text_header("References", "foobar").unwrap();
    assert_eq!(
        HeaderBody::Text(b"foobar".to_vec()),
        headers.get("References").unwrap().get_body()
    );
}

#[test]
fn testReferencesAcceptsIdentifierValues() {
    let mut headers = Headers::default();
    headers
        .add_id_header("References", ["foo@bar.com"])
        .unwrap();
    assert_eq!(
        "<foo@bar.com>",
        to_string(headers.get("References").unwrap().get_body_as_string())
    );
}

#[test]
fn testHeaderBody() {
    let mut headers = Headers::default();
    assert!(headers.get_header_body("Content-Type").is_none());
    headers
        .set_header_body(
            HeaderType::Text,
            "Content-Type",
            HeaderBody::Text(b"type".to_vec()),
        )
        .unwrap();
    assert_eq!(
        Some(HeaderBody::Text(b"type".to_vec())),
        headers.get_header_body("Content-Type")
    );
}

#[test]
fn testHeaderParameter() {
    let mut headers = Headers::default();
    assert!(
        headers
            .get_header_parameter("Content-Disposition", "name")
            .unwrap()
            .is_none()
    );

    headers
        .add_parameterized_header("Content-Disposition", "name", NO_PARAMS)
        .unwrap();
    headers
        .set_header_parameter("Content-Disposition", "name", Some(b"foo"))
        .unwrap();
    assert_eq!(
        Some(b"foo".to_vec()),
        headers
            .get_header_parameter("Content-Disposition", "name")
            .unwrap()
    );
}

#[test]
fn testHeaderParameterNotDefined() {
    let mut headers = Headers::default();
    let error = headers
        .set_header_parameter("Content-Disposition", "name", Some(b"foo"))
        .unwrap_err();
    assert!(is_logic_exception(&error));
}

#[test]
fn testSetHeaderParameterNotParameterized() {
    let mut headers = Headers::default();
    headers
        .add_text_header("Content-Disposition", "name")
        .unwrap();
    let error = headers
        .set_header_parameter("Content-Disposition", "name", Some(b"foo"))
        .unwrap_err();
    assert!(is_logic_exception(&error));
}

#[test]
fn testPathHeaderHasNoName() {
    let mut headers = Headers::default();
    headers
        .add_path_header(
            "Return-Path",
            Address::new("some@path", "any ignored name").unwrap(),
        )
        .unwrap();
    assert_eq!(
        "<some@path>",
        to_string(headers.get("Return-Path").unwrap().get_body_as_string())
    );
}

#[test]
fn testInvalidHeaderNameIsRejected() {
    const NAME: &str = "X-A\r\nX-Injected: value";
    // provideHeaderMethods()
    let results: [(&str, php2rs_rustfony_mime::Result<()>); 8] = [
        (
            "addTextHeader",
            Headers::default().add_text_header(NAME, "value").map(drop),
        ),
        (
            "addParameterizedHeader",
            Headers::default()
                .add_parameterized_header(NAME, "value", [("param", Some("foo"))])
                .map(drop),
        ),
        (
            "addMailboxListHeader",
            Headers::default()
                .add_mailbox_list_header(NAME, ["fabien@symfony.com"])
                .map(drop),
        ),
        (
            "addMailboxHeader",
            Headers::default()
                .add_mailbox_header(NAME, "fabien@symfony.com")
                .map(drop),
        ),
        (
            "addPathHeader",
            Headers::default()
                .add_path_header(NAME, "fabien@symfony.com")
                .map(drop),
        ),
        (
            "addDateHeader",
            Headers::default()
                .add_date_header(NAME, DateTimeImmutable::now())
                .map(drop),
        ),
        (
            "addIdHeader",
            Headers::default()
                .add_id_header(NAME, ["some@id"])
                .map(drop),
        ),
        (
            "addHeader",
            Headers::default().add_header(NAME, "value").map(drop),
        ),
    ];
    for (method, result) in results {
        let error = result.unwrap_err();
        assert!(
            error.is_a("Symfony\\Component\\Mime\\Exception\\RfcComplianceException"),
            "{method}"
        );
    }
}
