//! Upstream: symfony/fake-chat-notifier Tests/FakeChatEmailTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_fake_chat_notifier::FakeChatEmailTransport;
use rstest::rstest;
use symfony_mime::email::Email;
use symfony_mime::header::{Header, HeaderBody};
use symfony_mime::message::AnyMessage;
use symfony_mime::part::Body;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::mock_client;
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::{DummyMailer, TestOptions, transport_test_case as test_case};
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport_named(
    client: Option<SharedHttpClient>,
    transport_name: Option<&str>,
) -> FakeChatEmailTransport {
    let transport = FakeChatEmailTransport::new(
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

fn create_transport(client: Option<SharedHttpClient>) -> FakeChatEmailTransport {
    create_transport_named(client, None)
}

#[rstest]
#[case::d0(
    "fakechat+email://default?to=recipient@email.net&from=sender@email.net",
    create_transport(None)
)]
#[case::d1(
    "fakechat+email://mailchimp?to=recipient@email.net&from=sender@email.net",
    create_transport_named(None, Some("mailchimp"))
)]
fn testToString(#[case] expected: &str, #[case] transport: FakeChatEmailTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
fn testSupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: FakeChatEmailTransport,
) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: FakeChatEmailTransport,
) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: FakeChatEmailTransport,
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

/// `new ChatMessage($subject, new TestOptions(['recipient_id' => ...]))`.
fn chat_for(subject: &str, recipient: &str) -> SharedMessage {
    chat_with(
        subject,
        options(TestOptions::new(PhpArray::from_iter([(
            "recipient_id",
            Value::from(recipient),
        )]))),
    )
}

/// Sends `$message` with a `DummyMailer` and returns the e-mail it got.
fn send(message: &SharedMessage, transport_name: Option<&str>) -> Email {
    let mailer = Arc::new(DummyMailer::default());
    let transport = FakeChatEmailTransport::new(
        mailer.clone(),
        "recipient@email.net",
        "sender@email.net",
        None,
        None,
    )
    .unwrap();
    transport.set_host(transport_name);

    transport.send(message).unwrap();

    let sent_email = mailer.get_sent_email();
    let sent_email = sent_email.lock();
    let AnyMessage::Email(email) = &*sent_email else {
        panic!("an Email");
    };
    (**email).clone()
}

fn assert_email(email: &Email, subject: &str, body: &str) {
    assert_eq!(
        b"recipient@email.net".to_vec(),
        email.get_to()[0].get_encoded_address().unwrap()
    );
    assert_eq!(
        b"sender@email.net".to_vec(),
        email.get_from()[0].get_encoded_address().unwrap()
    );
    assert_eq!(Some(subject.as_bytes().to_vec()), email.get_subject());
    assert!(matches!(
        email.get_text_body(),
        Some(Body::String(text)) if text == body.as_bytes()
    ));
}

fn x_transport(email: &Email) -> Option<HeaderBody> {
    email.get_headers().get("X-Transport").map(Header::get_body)
}

#[test]
fn testSendWithDefaultTransportAndWithRecipient() {
    let email = send(&chat_for("Hello!", "Oskar"), None);

    assert_email(&email, "New Chat message for recipient: Oskar", "Hello!");
    assert!(!email.get_headers().has("X-Transport"));
}

#[test]
fn testSendWithDefaultTransportAndWithoutRecipient() {
    let email = send(&chat("Hello!"), None);

    assert_email(
        &email,
        "New Chat message without specified recipient!",
        "Hello!",
    );
    assert!(!email.get_headers().has("X-Transport"));
}

#[test]
fn testSendWithCustomTransportAndWithRecipient() {
    let email = send(&chat_for("Hello!", "Oskar"), Some("mailchimp"));

    assert_email(&email, "New Chat message for recipient: Oskar", "Hello!");
    assert!(email.get_headers().has("X-Transport"));
    assert!(matches!(
        x_transport(&email),
        Some(HeaderBody::Text(name)) if name == b"mailchimp"
    ));
}

#[test]
fn testSendWithCustomTransportAndWithoutRecipient() {
    let email = send(&chat("Hello!"), Some("mailchimp"));

    assert_email(
        &email,
        "New Chat message without specified recipient!",
        "Hello!",
    );
    assert!(email.get_headers().has("X-Transport"));
    assert!(matches!(
        x_transport(&email),
        Some(HeaderBody::Text(name)) if name == b"mailchimp"
    ));
}
