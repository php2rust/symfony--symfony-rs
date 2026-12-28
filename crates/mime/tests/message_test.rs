//! MessageTest.php at symfony/mime v8.2.2. `assertSame()` of a body or
//! headers compares values (a `Message` holds its own copy).
//! testSymfonySerialize is in the serializer crate
//! (`crates/serializer/tests/mime_component/message_test.rs`): it needs
//! symfony/serializer's `MimeMessageNormalizer`.
//!
//! testGetPreparedHeadersDateFollowsClockMockWithoutTheClockComponent is
//! `n/a`: the clock is a feature of the crate, chosen at build time.
//!
//! Upstream: symfony/mime Tests/MessageTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_clock::test::ClockSensitiveTrait;
use php2rs_rustfony_mime::header::{
    Header, HeaderBody, Headers, MailboxListHeader, UnstructuredHeader,
};
use php2rs_rustfony_mime::message::Message;
use php2rs_rustfony_mime::part::{Part, TextPart};
use php2rs_rustfony_mime::{Address, Group};

use crate::common::assert_matches_format;

fn from(addresses: &[&str]) -> Message {
    let mut message = Message::default();
    message
        .get_headers_mut()
        .add_mailbox_list_header("From", addresses.iter().copied())
        .unwrap();
    message
}

fn is_logic_exception(error: &php2rs_rustfony_mime::Error) -> bool {
    error.is_a("LogicException")
}

#[test]
fn testConstruct() {
    let m = Message::default();
    assert!(m.get_body().is_none());
    assert_eq!(&Headers::default(), m.get_headers());

    let mut h = Headers::default();
    h.add_date_header("Date", DateTimeImmutable::now()).unwrap();
    let b = Part::Text(TextPart::plain("content").unwrap());
    let m = Message::new(Some(h.clone()), Some(b.clone()));
    assert_eq!(Some(&b), m.get_body());
    assert_eq!(&h, m.get_headers());

    let mut m = Message::default();
    m.set_body(Some(b.clone()));
    m.set_headers(h.clone());
    assert_eq!(Some(&b), m.get_body());
    assert_eq!(&h, m.get_headers());
}

#[test]
fn testGetPreparedHeadersThrowsWhenNoFrom() {
    let error = Message::default().get_prepared_headers().unwrap_err();
    assert!(is_logic_exception(&error));
}

#[test]
fn testGetPreparedHeadersCloneHeaders() {
    let message = from(&["fabien@symfony.com"]);
    // assertNotSame(): a copy, with the headers it adds.
    assert_ne!(
        &message.get_prepared_headers().unwrap(),
        message.get_headers()
    );
}

#[test]
fn testGetPreparedHeadersSetRequiredHeaders() {
    let message = from(&["fabien@symfony.com"]);
    let headers = message.get_prepared_headers().unwrap();
    assert!(headers.has("MIME-Version"));
    assert!(headers.has("Message-ID"));
    assert!(headers.has("Date"));
    assert!(!headers.has("Bcc"));
}

#[test]
fn testGetPreparedHeaders() {
    let message = from(&["fabien@symfony.com"]);
    let h = message.get_prepared_headers().unwrap();
    assert_eq!(4, h.all().count());
    let expected: Header = MailboxListHeader::new(
        "From",
        vec![Address::new("fabien@symfony.com", "").unwrap()],
    )
    .unwrap()
    .into();
    assert_eq!(Some(&expected), h.get("From"));
    let expected: Header = UnstructuredHeader::new("MIME-Version", "1.0")
        .unwrap()
        .into();
    assert_eq!(Some(&expected), h.get("mime-version"));
    assert!(h.has("Message-Id"));
    assert!(h.has("Date"));

    let mut message = from(&["fabien@symfony.com"]);
    let n = DateTimeImmutable::now();
    message
        .get_headers_mut()
        .add_date_header("Date", n.clone())
        .unwrap();
    assert_eq!(
        Some(HeaderBody::Date(n)),
        message
            .get_prepared_headers()
            .unwrap()
            .get_header_body("Date")
    );

    let mut message = from(&["fabien@symfony.com"]);
    message
        .get_headers_mut()
        .add_mailbox_list_header("Bcc", ["fabien@symfony.com"])
        .unwrap();
    assert!(message.get_prepared_headers().unwrap().get("Bcc").is_none());
}

#[test]
fn testGetPreparedHeadersDateFollowsTheClock() {
    let _clock = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time("2005-10-15 12:34:56").unwrap();
    let message = from(&["fabien@symfony.com"]);

    let headers = message.get_prepared_headers().unwrap();
    assert_eq!(
        HeaderBody::Date(clock.now()),
        headers.get("Date").unwrap().get_body()
    );
}

#[test]
fn testGetPreparedHeadersWithNoFrom() {
    let error = Message::default().get_prepared_headers().unwrap_err();
    assert!(is_logic_exception(&error));
}

#[test]
fn testGetPreparedHeadersWithNamedFrom() {
    let mut message = Message::default();
    message
        .get_headers_mut()
        .add_mailbox_list_header(
            "From",
            [Address::new("fabien@symfony.com", "Fabien").unwrap()],
        )
        .unwrap();
    let h = message.get_prepared_headers().unwrap();
    let expected: Header = MailboxListHeader::new(
        "From",
        vec![Address::new("fabien@symfony.com", "Fabien").unwrap()],
    )
    .unwrap()
    .into();
    assert_eq!(Some(&expected), h.get("From"));
    assert!(h.has("Message-Id"));
}

fn sender(message: &Message) -> Option<String> {
    match message.get_prepared_headers().unwrap().get("Sender") {
        Some(Header::Mailbox(h)) => {
            Some(String::from_utf8_lossy(h.get_address().get_address()).into_owned())
        }
        _ => None,
    }
}

#[test]
fn testGetPreparedHeadersHasSenderWhenNeeded() {
    let message = from(&["fabien@symfony.com"]);
    assert!(sender(&message).is_none());

    let message = from(&["fabien@symfony.com", "lucas@symfony.com"]);
    assert_eq!(Some("fabien@symfony.com".to_owned()), sender(&message));

    let mut message = from(&["fabien@symfony.com", "lucas@symfony.com"]);
    message
        .get_headers_mut()
        .add_mailbox_header("Sender", "thomas@symfony.com")
        .unwrap();
    assert_eq!(Some("thomas@symfony.com".to_owned()), sender(&message));
}

/// A message whose `From` has a group with these addresses.
fn from_group(name: &str, addresses: &[&str]) -> Message {
    let group = Group::new(name, addresses.iter().copied()).unwrap();
    let mut message = Message::default();
    message
        .get_headers_mut()
        .add_mailbox_list_header("From", [group])
        .unwrap();
    message
}

#[test]
fn testGetPreparedHeadersCountsTheMailboxesOfAGroupInFrom() {
    let message = from_group("Friends", &["fabien@symfony.com"]);
    assert!(!message.get_prepared_headers().unwrap().has("Sender"));

    let message = from_group("Friends", &["fabien@symfony.com", "lucas@symfony.com"]);
    let headers = message.get_prepared_headers().unwrap();
    assert_eq!(
        HeaderBody::Address(Address::new("fabien@symfony.com", "").unwrap()),
        headers.get("Sender").unwrap().get_body()
    );
}

#[test]
fn testGetPreparedHeadersWithAnEmptyGroupInFromAndASender() {
    let mut message = from_group("Automated System", &[]);
    message
        .get_headers_mut()
        .add_mailbox_header("Sender", "robot@symfony.com")
        .unwrap();

    let headers = message.get_prepared_headers().unwrap();
    let string =
        |name: &str| String::from_utf8(headers.get(name).unwrap().to_string().unwrap()).unwrap();

    assert_eq!("From: Automated System:;", string("From"));
    assert_eq!("Sender: robot@symfony.com", string("Sender"));
    assert!(string("Message-ID").ends_with("@symfony.com>"));
}

#[test]
fn testGenerateMessageIdWithAGroupInFrom() {
    let message = from_group("Friends", &["fabien@symfony.com"]);
    assert!(
        message
            .generate_message_id()
            .unwrap()
            .ends_with("@symfony.com")
    );
}

#[test]
fn testGenerateMessageIdThrowsWhenFromOnlyHasAnEmptyGroup() {
    let error = from_group("undisclosed-recipients", &[])
        .generate_message_id()
        .unwrap_err();
    assert!(is_logic_exception(&error));
    assert_eq!(
        "A \"From\" header must have at least one email address.",
        error.message()
    );
}

#[test]
fn testGenerateMessageIdThrowsWhenHasFromButNoAddresses() {
    let message = from(&[]);
    let error = message.generate_message_id().unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\LogicException"));
}

#[test]
fn testGenerateMessageIdThrowsWhenNeitherFromNorSenderIsPresent() {
    let error = Message::default().generate_message_id().unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\LogicException"));
    assert_eq!(
        "An email must have a \"From\" or a \"Sender\" header.",
        error.message()
    );
}

fn lf(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap().replace("\r\n", "\n")
}

#[test]
fn testToString() {
    let message = from(&["fabien@symfony.com"]);
    let expected = "From: fabien@symfony.com\nMIME-Version: 1.0\nDate: %s\nMessage-ID: <%s@symfony.com>\nContent-Type: text/plain; charset=utf-8\nContent-Transfer-Encoding: quoted-printable\n\n";
    assert_matches_format(expected, &lf(message.to_string().unwrap()));
    assert_matches_format(expected, &lf(message.to_iterable().unwrap().concat()));

    let mut message = Message::new(None, Some(Part::Text(TextPart::plain("content").unwrap())));
    message
        .get_headers_mut()
        .add_mailbox_list_header("From", ["fabien@symfony.com"])
        .unwrap();
    let expected = "From: fabien@symfony.com\nMIME-Version: 1.0\nDate: %s\nMessage-ID: <%s@symfony.com>\nContent-Type: text/plain; charset=utf-8\nContent-Transfer-Encoding: quoted-printable\n\ncontent";
    assert_matches_format(expected, &lf(message.to_string().unwrap()));
    assert_matches_format(expected, &lf(message.to_iterable().unwrap().concat()));
}

/// A header name and its addresses.
type Field<'a> = (&'a str, &'a [&'a str]);

#[test]
fn testEnsureValidity() {
    // ensureValidityProvider()
    let cases: [(&str, &[Field], Option<&str>); 5] = [
        (
            "Valid address fields",
            &[
                ("To", &["dummy@symfony.com"]),
                ("From", &["test@symfony.com"]),
            ],
            None,
        ),
        (
            "No destination address fields",
            &[("From", &["test@symfony.com"])],
            Some("An email must have a \"To\", \"Cc\", or \"Bcc\" header."),
        ),
        (
            "Empty destination address fields",
            &[("To", &[]), ("From", &["test@symfony.com"])],
            Some("An email must have a \"To\", \"Cc\", or \"Bcc\" header."),
        ),
        (
            "No originator fields",
            &[("To", &["dummy@symfony.com"])],
            Some("An email must have a \"From\" or a \"Sender\" header."),
        ),
        (
            "Empty originator fields",
            &[("To", &["dummy@symfony.com"]), ("From", &[])],
            Some("An email must have a \"From\" or a \"Sender\" header."),
        ),
    ];
    for (case, headers, exception) in cases {
        let mut m = Message::default();
        for (name, value) in headers {
            m.get_headers_mut()
                .add_mailbox_list_header(name, value.iter().copied())
                .unwrap();
        }
        match exception {
            None => m.ensure_validity().unwrap(),
            Some(message) => {
                let error = m.ensure_validity().unwrap_err();
                assert!(
                    error.is_a("Symfony\\Component\\Mime\\Exception\\LogicException"),
                    "{case}"
                );
                assert_eq!(message, error.message(), "{case}");
            }
        }
    }
}
