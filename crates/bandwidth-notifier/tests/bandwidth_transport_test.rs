//! Upstream: symfony/bandwidth-notifier Tests/BandwidthTransportTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_bandwidth_notifier::{BandwidthOptions, BandwidthTransport};
use rstest::rstest;
use symfony_notifier::message::{ChatMessage, SharedMessage, SmsMessage};
use symfony_notifier::test::http::{
    Returned, callback_client, json_encode, mock_client, mock_response, recording_client,
};
use symfony_notifier::test::{DummyMessage, transport_test_case as test_case};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>, from: &str) -> BandwidthTransport {
    BandwidthTransport::new(
        "username",
        "password",
        from,
        "account_id",
        "application_id",
        Some("priority"),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn transport() -> BandwidthTransport {
    create_transport(None, "from")
}

fn sms(phone: &str, subject: &str, from: &str, options: Option<BandwidthOptions>) -> SharedMessage {
    Arc::new(
        SmsMessage::new(
            phone,
            subject,
            from,
            options.map(|o| Arc::new(o) as symfony_notifier::message::SharedOptions),
        )
        .unwrap(),
    )
}

fn id_response() -> Returned {
    let body = json_encode(&Value::Array(PhpArray::from_iter([(
        "id",
        Value::from("foo"),
    )])));
    Returned::Response(mock_response(&body, 202))
}

#[rstest]
#[case::no_zero_at_start_if_phone_number("+0")]
#[case::phone_number_too_short("+1")]
fn testInvalidArgumentExceptionIsThrownIfFromIsInvalid(#[case] from: &str) {
    let transport = create_transport(None, from);
    let error = transport
        .send(&sms("+33612345678", "Hello!", "", None))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(
        format!(
            "The \"From\" number \"{from}\" is not a valid phone number. The number must be in E.164 format."
        ),
        error.message()
    );
}

#[rstest]
#[case::d0("+11")]
#[case::d1("+112")]
#[case::d2("+1123")]
#[case::d3("+11234")]
#[case::d4("+112345")]
#[case::d5("+1123456")]
#[case::d6("+11234567")]
#[case::d7("+112345678")]
#[case::d8("+1123456789")]
#[case::d9("+11234567891")]
#[case::d10("+112345678912")]
#[case::d11("+1123456789123")]
#[case::d12("+11234567891234")]
#[case::d13("+112345678912345")]
fn testNoInvalidArgumentExceptionIsThrownIfFromIsValid(#[case] from: &str) {
    let message = sms("+33612345678", "Hello!", "", None);
    let client = callback_client(|method, url, _| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://messaging.bandwidth.com/api/v2/users/account_id/messages",
            url
        );
        id_response()
    });
    let transport = create_transport(Some(client), from);
    let sent_message = transport.send(&message).unwrap().unwrap();
    assert_eq!(Some("foo".to_owned()), sent_message.get_message_id());
}

#[rstest]
#[case::d0(
    "9900000",
    "https://messaging.bandwidth.com/api/v2/users/9900000/messages"
)]
#[case::d1(
    "../../x#",
    "https://messaging.bandwidth.com/api/v2/users/..%2F..%2Fx%23/messages"
)]
#[case::d2(
    "9900000/media?",
    "https://messaging.bandwidth.com/api/v2/users/9900000%2Fmedia%3F/messages"
)]
fn testSendPutsTheAccountIdInOnePathSegment(#[case] account_id: &str, #[case] expected_url: &str) {
    let requested_url = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&requested_url);
    let client = callback_client(move |_, url, _| {
        *seen.lock().unwrap() = Some(url.to_owned());
        id_response()
    });
    let transport = create_transport(Some(client), "+11");
    let options = BandwidthOptions::default().account_id(account_id);
    transport
        .send(&sms("+33612345678", "Hello!", "", Some(options)))
        .unwrap();
    assert_eq!(
        Some(expected_url.to_owned()),
        *requested_url.lock().unwrap()
    );
}

#[rstest]
#[case::d0(".")]
#[case::d1("..")]
fn testSendThrowsWhenTheAccountIdIsADotSegment(#[case] account_id: &str) {
    let transport = create_transport(None, "+11");
    let options = BandwidthOptions::default().account_id(account_id);
    let error = transport
        .send(&sms("+33612345678", "Hello!", "", Some(options)))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(
        format!("\"{account_id}\" is not a valid account id."),
        error.message()
    );
}

#[rstest]
#[case::d0(
    "bandwidth://messaging.bandwidth.com?from=from&account_id=account_id&application_id=application_id&priority=priority",
    transport()
)]
fn testToString(#[case] expected: &str, #[case] transport: BandwidthTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!", "", None))]
#[case::d1(sms(
    "0611223344",
    "Hello!",
    "from",
    Some(BandwidthOptions::new(PhpArray::from_iter([("from", Value::from("from"))])))
))]
fn testSupportedMessages(#[case] message: SharedMessage) {
    test_case::supported_messages(&message, &transport());
}

fn unsupported() -> [SharedMessage; 2] {
    [
        Arc::new(ChatMessage::new("Hello!", None)),
        DummyMessage::shared(),
    ]
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testUnsupportedMessages(#[case] index: usize) {
    test_case::unsupported_messages(&unsupported()[index], &transport());
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(#[case] index: usize) {
    test_case::unsupported_messages_throw(&unsupported()[index], &transport());
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&transport());
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&transport());
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&transport());
}

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) = recording_client(|_, _, _| mock_response(r#"{"id":"1"}"#, 202));

    create_transport(Some(client), "+33612345679")
        .send(&sms("+33612345678", "0", "", None))
        .unwrap();

    assert!(Value::from("0").identical(&requests.json("text")));
}
