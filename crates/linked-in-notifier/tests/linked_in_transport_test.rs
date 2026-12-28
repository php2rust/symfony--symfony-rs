//! Upstream: symfony/linked-in-notifier Tests/LinkedInTransportTest.php

use std::sync::Arc;

use php2rs_rustfony_linked_in_notifier::{LinkedInAuthorType, LinkedInTransport};
use rstest::rstest;
use symfony_notifier::message::{ChatMessage, SharedMessage};
use symfony_notifier::notification::Notification;
use symfony_notifier::test::http::{
    Returned, callback_client, mock_client, mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::{TestOptions, transport_test_case as test_case};
use symfony_notifier::transport::http_support::{at, text};
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Notifier\\Exception\\TransportException";

fn create_transport(client: Option<SharedHttpClient>) -> LinkedInTransport {
    let transport = LinkedInTransport::new(
        "AuthToken",
        "AccountId",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

/// `createTransport($client, 'organization')`.
fn create_organization_transport(client: Option<SharedHttpClient>) -> LinkedInTransport {
    create_transport(client).with_author_type(LinkedInAuthorType::Organization)
}

#[rstest]
#[case::d0("linkedin://host.test", create_transport(None))]
#[case::d1(
    "linkedin://host.test?author=organization",
    create_organization_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: LinkedInTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: LinkedInTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: LinkedInTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: LinkedInTransport,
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

#[test]
fn testSendWithEmptyArrayResponseThrowsTransportException() {
    let client = responses_client(vec![mock_response("[]", 500)]);

    let transport = create_transport(Some(client));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
}

#[test]
fn testSendWithErrorResponseThrowsTransportException() {
    let client = responses_client(vec![mock_response("testErrorCode", 400)]);

    let transport = create_transport(Some(client));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(error.message().contains("testErrorCode"), "{error}");
}

/// The JSON body both send tests expect.
const EXPECTED_BODY: &str = r#"{"specificContent":{"com.linkedin.ugc.ShareContent":{"shareCommentary":{"attributes":[],"text":"testMessage"},"shareMediaCategory":"NONE"}},"visibility":{"com.linkedin.ugc.MemberNetworkVisibility":"PUBLIC"},"lifecycleState":"PUBLISHED","author":"urn:li:person:AccountId"}"#;

fn body_checking_client() -> SharedHttpClient {
    callback_client(|_method, _url, options| {
        assert_eq!(EXPECTED_BODY, text(at(options, "body")));

        Returned::Response(mock_response(r#"{"id":"42"}"#, 201))
    })
}

#[test]
fn testSendWithOptions() {
    let message = "testMessage";

    let transport = create_transport(Some(body_checking_client()));

    transport.send(&chat(message)).unwrap();
}

#[test]
fn testSendWithNotification() {
    let message = "testMessage";

    let notification = Arc::new(Notification::new(message, &[]));
    let chat_message: SharedMessage = Arc::new(ChatMessage::from_notification(&notification));

    let transport = create_transport(Some(body_checking_client()));

    transport.send(&chat_message).unwrap();
}

#[test]
fn testSendWithOrganizationAuthor() {
    let expected_body = r#"{"specificContent":{"com.linkedin.ugc.ShareContent":{"shareCommentary":{"attributes":[],"text":"testMessage"},"shareMediaCategory":"NONE"}},"visibility":{"com.linkedin.ugc.MemberNetworkVisibility":"PUBLIC"},"lifecycleState":"PUBLISHED","author":"urn:li:organization:AccountId"}"#;
    let client = callback_client(move |_method, _url, options| {
        assert_eq!(expected_body, text(at(options, "body")));

        Returned::Response(mock_response(r#"{"id":"42"}"#, 201))
    });
    let transport = create_organization_transport(Some(client));

    transport.send(&chat("testMessage")).unwrap();
}

#[test]
fn testSendWithInvalidOptions() {
    let client = responses_client(vec![mock_response("", 200)]);

    let transport = create_transport(Some(client));

    // `$this->createStub(MessageOptionsInterface::class)`.
    let error = transport
        .send(&chat_with("testMessage", options(TestOptions::default())))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
}
