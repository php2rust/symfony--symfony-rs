//! Upstream: symfony/mailer Tests/EnvelopeTest.php

use php2rs_rustfony_mailer::envelope::{DELAYED_CLASS, Recipient};
use php2rs_rustfony_mailer::{Envelope, SharedMessage};
use symfony_mime::group::AddressListArg;
use symfony_mime::header::{Header, Headers, PathHeader};
use symfony_mime::raw_message::RawMessage;
use symfony_mime::{Address, Group, Message};

fn address(email: &str) -> Address {
    Address::new(email, "").expect("valid address")
}

fn named(email: &str, name: &str) -> Address {
    Address::new(email, name).expect("valid address")
}

/// `new Group($name, $addresses)`.
fn group(name: &str, addresses: Vec<Address>) -> Group {
    Group::new(name, addresses).expect("valid group")
}

fn envelope_of(headers: Headers) -> Envelope {
    let message = SharedMessage::from(Message::new(Some(headers), None));
    Envelope::create(&message).expect("a message has headers")
}

#[test]
fn testConstructorWithAddressSender() {
    let e = Envelope::new(
        address("fabien@symfony.com"),
        vec![address("thomas@symfony.com")],
    )
    .expect("valid envelope");
    assert_eq!(
        address("fabien@symfony.com"),
        e.get_sender().expect("a sender")
    );
}

#[test]
fn testConstructorWithAddressSenderAndNonAsciiCharactersInLocalPartOfAddress() {
    let error = Envelope::new(
        address("fabièn@symfony.com"),
        vec![address("thomas@symfony.com")],
    )
    .expect_err("a non-ASCII local part");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "Invalid sender \"fabièn@symfony.com\": non-ASCII characters not supported in local-part of email.",
        error.message()
    );
}

#[test]
fn testConstructorWithNamedAddressSender() {
    let sender = named("fabien@symfony.com", "Fabien");
    let e =
        Envelope::new(sender.clone(), vec![address("thomas@symfony.com")]).expect("valid envelope");
    assert_eq!(sender, e.get_sender().expect("a sender"));
}

#[test]
fn testConstructorWithAddressRecipients() {
    let e = Envelope::new(
        address("fabien@symfony.com"),
        vec![
            address("thomas@symfony.com"),
            named("lucas@symfony.com", "Lucas"),
        ],
    )
    .expect("valid envelope");
    assert_eq!(
        vec![address("thomas@symfony.com"), address("lucas@symfony.com")],
        e.get_recipients()
    );
}

#[test]
fn testConstructorWithNoRecipients() {
    let error = Envelope::new(address("fabien@symfony.com"), Vec::new()).expect_err("no recipient");
    assert!(error.is_a("InvalidArgumentException"));
}

#[test]
fn testConstructorWithWrongRecipients() {
    // ['lucas@symfony.com']: a string, not an Address
    let error = Envelope::with_recipients(
        address("fabien@symfony.com"),
        vec![Recipient::Other("string".to_owned())],
    )
    .expect_err("a string recipient");
    assert!(error.is_a("InvalidArgumentException"));
}

#[test]
fn testSenderFromHeaders() {
    let mut headers = Headers::default();
    let return_path = named("return@symfony.com", "return");
    headers
        .add_path_header("Return-Path", return_path.clone())
        .expect("header");
    headers
        .add_mailbox_list_header("To", ["to@symfony.com"])
        .expect("header");
    assert_eq!(
        return_path,
        envelope_of(headers).get_sender().expect("a sender")
    );

    let mut headers = Headers::default();
    let sender = named("sender@symfony.com", "sender");
    headers
        .add_mailbox_header("Sender", sender.clone())
        .expect("header");
    headers
        .add_mailbox_list_header("To", ["to@symfony.com"])
        .expect("header");
    assert_eq!(sender, envelope_of(headers).get_sender().expect("a sender"));

    let mut headers = Headers::default();
    let from = named("from@symfony.com", "from");
    headers
        .add_mailbox_list_header("From", [from.clone(), address("some@symfony.com")])
        .expect("header");
    headers
        .add_mailbox_list_header("To", ["to@symfony.com"])
        .expect("header");
    assert_eq!(from, envelope_of(headers).get_sender().expect("a sender"));
}

#[test]
fn testSenderFromHeadersFailsWithNonAsciiCharactersInLocalPart() {
    let header = PathHeader::new("Return-Path", address("fabièn@symfony.com")).expect("header");
    let headers = Headers::new([Header::Path(header)]).expect("headers");
    let error = envelope_of(headers)
        .get_sender()
        .expect_err("a non-ASCII local part");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "Invalid sender \"fabièn@symfony.com\": non-ASCII characters not supported in local-part of email.",
        error.message()
    );
}

#[test]
fn testSenderFromHeadersWithoutFrom() {
    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header("To", ["to@symfony.com"])
        .expect("header");
    let message = SharedMessage::from(Message::new(Some(headers), None));
    let e = Envelope::create(&message).expect("a message has headers");
    let from = named("from@symfony.com", "from");
    message
        .with_headers_mut(|headers| {
            headers
                .add_mailbox_list_header("From", [from.clone()])
                .map(|_| ())
        })
        .expect("a message has headers")
        .expect("header");
    assert_eq!(DELAYED_CLASS, e.class());
    assert_eq!(from, e.get_sender().expect("a sender"));
}

#[test]
fn testSenderFromHeadersWithMultipleHeaders() {
    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header(
            "From",
            [
                named("from@symfony.com", "from"),
                address("some@symfony.com"),
            ],
        )
        .expect("header");
    headers
        .add_path_header("Return-Path", named("return@symfony.com", "return"))
        .expect("header");
    let sender = named("sender@symfony.com", "sender");
    headers
        .add_mailbox_header("Sender", sender.clone())
        .expect("header");
    headers
        .add_mailbox_list_header("To", ["to@symfony.com"])
        .expect("header");
    assert_eq!(sender, envelope_of(headers).get_sender().expect("a sender"));

    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header(
            "From",
            [
                named("from@symfony.com", "from"),
                address("some@symfony.com"),
            ],
        )
        .expect("header");
    let return_path = named("return@symfony.com", "return");
    headers
        .add_path_header("Return-Path", return_path.clone())
        .expect("header");
    headers
        .add_mailbox_list_header("To", ["to@symfony.com"])
        .expect("header");
    assert_eq!(
        return_path,
        envelope_of(headers).get_sender().expect("a sender")
    );
}

#[test]
fn testRecipientsFromHeaders() {
    let mut headers = Headers::default();
    headers
        .add_path_header("Return-Path", "return@symfony.com")
        .expect("header");
    headers
        .add_mailbox_list_header("To", [address("to@symfony.com")])
        .expect("header");
    headers
        .add_mailbox_list_header("Cc", [address("cc@symfony.com")])
        .expect("header");
    headers
        .add_mailbox_list_header("Bcc", [address("bcc@symfony.com")])
        .expect("header");
    assert_eq!(
        vec![
            address("to@symfony.com"),
            address("cc@symfony.com"),
            address("bcc@symfony.com")
        ],
        envelope_of(headers).get_recipients()
    );
}

#[test]
fn testUnicodeLocalparts() {
    // dømi means example and is reserved by the .fo registry
    let i = address("info@dømi.fo");
    let d = address("dømi@dømi.fo");
    let e = Envelope::new(i.clone(), vec![i.clone()]).expect("valid envelope");
    assert!(!e.any_address_has_unicode_localpart().expect("a sender"));
    let e = Envelope::new(i.clone(), vec![d.clone()]).expect("valid envelope");
    assert!(e.any_address_has_unicode_localpart().expect("a sender"));
    let e = Envelope::new(i.clone(), vec![i, d]).expect("valid envelope");
    assert!(e.any_address_has_unicode_localpart().expect("a sender"));
}

#[test]
fn testRecipientsFromHeadersWithNames() {
    let mut headers = Headers::default();
    headers
        .add_path_header("Return-Path", "return@symfony.com")
        .expect("header");
    headers
        .add_mailbox_list_header("To", [named("to@symfony.com", "to")])
        .expect("header");
    headers
        .add_mailbox_list_header("Cc", [named("cc@symfony.com", "cc")])
        .expect("header");
    headers
        .add_mailbox_list_header("Bcc", [named("bcc@symfony.com", "bcc")])
        .expect("header");
    assert_eq!(
        vec![
            named("to@symfony.com", "to"),
            named("cc@symfony.com", "cc"),
            named("bcc@symfony.com", "bcc"),
        ],
        envelope_of(headers).get_recipients()
    );
}

#[test]
fn testFromRawMessages() {
    let message = SharedMessage::from(RawMessage::new("Some raw email message"));
    let error = Envelope::create(&message).expect_err("a raw message");
    assert!(error.is_a("LogicException"));
}

#[test]
fn testRecipientsFromHeadersExpandGroups() {
    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header("From", ["from@symfony.com"])
        .expect("header");
    headers
        .add_mailbox_list_header("To", [group("undisclosed-recipients", vec![])])
        .expect("header");
    let friends = vec![address("helene@symfony.com"), address("thomas@symfony.com")];
    headers
        .add_mailbox_list_header(
            "Bcc",
            [
                AddressListArg::from(group("Friends", friends)),
                AddressListArg::from("fabien@symfony.com"),
            ],
        )
        .expect("header");
    assert_eq!(
        vec![
            address("helene@symfony.com"),
            address("thomas@symfony.com"),
            address("fabien@symfony.com"),
        ],
        envelope_of(headers).get_recipients()
    );
}

#[test]
fn testSenderFromHeadersUsesTheFirstMailboxOfAGroup() {
    let from = named("from@symfony.com", "from");
    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header("From", [group("Friends", vec![from.clone()])])
        .expect("header");
    headers
        .add_mailbox_list_header("To", ["to@symfony.com"])
        .expect("header");
    assert_eq!(from, envelope_of(headers).get_sender().expect("a sender"));
}

#[test]
fn testSenderFromHeadersFailsWhenFromHasNoMailbox() {
    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header("From", [group("Automated System", vec![])])
        .expect("header");
    headers
        .add_mailbox_list_header("To", ["to@symfony.com"])
        .expect("header");
    let error = envelope_of(headers).get_sender().expect_err("no sender");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\LogicException"));
    assert_eq!(
        "Unable to determine the sender of the message.",
        error.message()
    );
}
