//! Upstream: symfony/forty-six-elks-notifier Tests/FortySixElksTransportTest.php

use php2rs_rustfony_forty_six_elks_notifier::FortySixElksTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    mock_client, mock_response, recording_client, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> FortySixElksTransport {
    FortySixElksTransport::new(
        "api_username",
        "api_password",
        "Symfony",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("forty-six-elks://api.46elks.com?from=Symfony", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: FortySixElksTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("+46701111111", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: FortySixElksTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: FortySixElksTransport,
) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: FortySixElksTransport,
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
fn testSendSuccessfully() {
    let client = responses_client(vec![mock_response(
        include_str!("fixtures/success-response.json"),
        200,
    )]);
    let transport = create_transport(Some(client));
    let sent_message = transport
        .send(&sms("+46701111111", "Hello!"))
        .unwrap()
        .unwrap();

    assert_eq!(
        Some("s0231d6d7d6bc14a7e7734e466785c4ce".to_owned()),
        sent_message.get_message_id()
    );
}

#[rstest]
#[case::d0(
    401,
    "API access requires Basic HTTP authentication. Read documentation or examples.",
    "Unable to post the 46elks message: API access requires Basic HTTP authentication. Read documentation or examples."
)]
#[case::d1(
    403,
    "Missing key from",
    "Unable to post the 46elks message: Missing key from"
)]
fn testExceptionIsThrownWhenSendFailed(
    #[case] status_code: i64,
    #[case] content: &str,
    #[case] expected_exception_message: &str,
) {
    let client = responses_client(vec![mock_response(content, status_code)]);
    let transport = create_transport(Some(client));

    let error = transport.send(&sms("+46701111111", "Hello!")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(error.message().contains(expected_exception_message));
}

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) = recording_client(|_, _, _| mock_response(r#"{"id":"1"}"#, 200));

    create_transport(Some(client))
        .send(&sms("+33612345678", "0"))
        .unwrap();

    assert!(requests.body().contains("&message=0") || requests.body().starts_with("message=0"));
}
