//! Upstream: symfony/fake-sms-notifier Tests/FakeSmsEmailTransportTest.php

use std::sync::Arc;

use php2rs_rustfony_fake_sms_notifier::FakeSmsEmailTransport;
use php2rs_rustfony_fake_sms_notifier::mailer::DummyMailer;
use rstest::rstest;
use symfony_mime::email::Email;
use symfony_mime::header::{Header, HeaderBody};
use symfony_mime::message::AnyMessage;
use symfony_mime::part::Body;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::mock_client;
use symfony_notifier::test::messages::{chat, dummy, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport_named(
    client: Option<SharedHttpClient>,
    transport_name: Option<&str>,
) -> FakeSmsEmailTransport {
    let transport = FakeSmsEmailTransport::new(
        Arc::new(DummyMailer::default()),
        "recipient@email.net",
        "sender@email.net",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    if transport_name.is_some() {
        transport.set_host(transport_name);
    }
    transport
}

fn create_transport(client: Option<SharedHttpClient>) -> FakeSmsEmailTransport {
    create_transport_named(client, None)
}

#[rstest]
#[case::d0(
    "fakesms+email://default?to=recipient@email.net&from=sender@email.net",
    create_transport(None)
)]
#[case::d1(
    "fakesms+email://mailchimp?to=recipient@email.net&from=sender@email.net",
    create_transport_named(None, Some("mailchimp"))
)]
fn testToString(#[case] expected: &str, #[case] transport: FakeSmsEmailTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(sms("+33611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: FakeSmsEmailTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: FakeSmsEmailTransport,
) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: FakeSmsEmailTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport(None));
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None));
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport(None));
}

/// Sends `$message` with a `DummyMailer` and returns the e-mail it got.
fn send(message: &SharedMessage, transport_name: Option<&str>, to: &str, from: &str) -> Email {
    let mailer = Arc::new(DummyMailer::default());
    let transport = FakeSmsEmailTransport::new(mailer.clone(), to, from, None, None).unwrap();
    transport.set_host(transport_name);

    transport.send(message).unwrap();

    let sent_email = mailer.sent_email().unwrap();
    let sent_email = sent_email.lock();
    let AnyMessage::Email(email) = &*sent_email else {
        panic!("an Email");
    };
    (**email).clone()
}

fn assert_email(email: &Email, to: &str, from: &str, subject: &str) {
    assert_eq!(
        to.as_bytes().to_vec(),
        email.get_to()[0].get_encoded_address().unwrap()
    );
    assert_eq!(
        from.as_bytes().to_vec(),
        email.get_from()[0].get_encoded_address().unwrap()
    );
    assert_eq!(Some(subject.as_bytes().to_vec()), email.get_subject());
}

fn assert_text_body(email: &Email, body: &str) {
    assert!(matches!(
        email.get_text_body(),
        Some(Body::String(text)) if text == body.as_bytes()
    ));
}

#[test]
fn testSendWithDefaultTransport() {
    let email = send(
        &sms("0611223344", "Hello!"),
        None,
        "recipient@email.net",
        "sender@email.net",
    );

    assert_email(
        &email,
        "recipient@email.net",
        "sender@email.net",
        "New SMS on phone number: 0611223344",
    );
    assert_text_body(&email, "Hello!");
    assert!(!email.get_headers().has("X-Transport"));
}

#[test]
fn testSendWithCustomTransport() {
    let email = send(
        &sms("0611223344", "Hello!"),
        Some("mailchimp"),
        "recipient@email.net",
        "sender@email.net",
    );

    assert_email(
        &email,
        "recipient@email.net",
        "sender@email.net",
        "New SMS on phone number: 0611223344",
    );
    assert_text_body(&email, "Hello!");
    assert!(email.get_headers().has("X-Transport"));
    assert!(matches!(
        email.get_headers().get("X-Transport").map(Header::get_body),
        Some(HeaderBody::Text(name)) if name == b"mailchimp"
    ));
}

#[test]
fn testSendWithFromInSmsMessage() {
    let email = send(
        &sms_with("0611223344", "Hello!", "+33611223344", None),
        None,
        "recipient@example.com",
        "sender@example.com",
    );

    assert_email(
        &email,
        "recipient@example.com",
        "sender@example.com",
        "New SMS on phone number: 0611223344",
    );
}
