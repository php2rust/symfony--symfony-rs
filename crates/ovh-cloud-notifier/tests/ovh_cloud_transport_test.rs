//! Upstream: symfony/ovh-cloud-notifier Tests/OvhCloudTransportTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_ovh_cloud_notifier::OvhCloudTransport;
use rstest::rstest;
use sha1::{Digest, Sha1};
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, header_lines, json_encode, mock_client, mock_response,
    responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(
    client: Option<SharedHttpClient>,
    sender: Option<&str>,
    no_stop_clause: bool,
) -> OvhCloudTransport {
    OvhCloudTransport::new(
        "applicationKey",
        "applicationSecret",
        "consumerKey",
        "serviceName",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
    .set_sender(sender)
    .set_no_stop_clause(no_stop_clause)
}

#[rstest]
#[case::d0(
    "ovhcloud://eu.api.ovh.com?service_name=serviceName",
    create_transport(None, None, false)
)]
#[case::d1(
    "ovhcloud://eu.api.ovh.com?service_name=serviceName",
    create_transport(None, None, true)
)]
#[case::d2(
    "ovhcloud://eu.api.ovh.com?service_name=serviceName&sender=sender",
    create_transport(None, Some("sender"), false)
)]
fn testToString(#[case] expected: &str, #[case] transport: OvhCloudTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None, None, false))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: OvhCloudTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None, None, false))]
#[case::d1(dummy(), create_transport(None, None, false))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: OvhCloudTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None, None, false))]
#[case::d1(dummy(), create_transport(None, None, false))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: OvhCloudTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport(None, None, false));
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None, None, false));
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport(None, None, false));
}

fn sent_data() -> String {
    json_encode(&Value::Array(PhpArray::from_iter([
        ("totalCreditsRemoved", Value::Int(1)),
        ("invalidReceivers", Value::Array(PhpArray::new())),
        (
            "ids",
            Value::Array(PhpArray::list([Value::Int(26_929_925)])),
        ),
        (
            "validReceivers",
            Value::Array(PhpArray::list([Value::from("0611223344")])),
        ),
    ])))
}

/// `#[Group('time-sensitive')]`: `ClockMock` fixes `time()`.
#[rstest]
#[case::without_a_slash("hello")]
#[case::including_a_slash("hel/lo")]
fn testValidSignature(#[case] message: &str) {
    let time = php2rs_compatibility_tools::value::clock::time();
    let _clock = php2rs_compatibility_tools::value::clock::mock(time);
    let sms_message = sms("0611223344", message);

    let data = sent_data();
    // `$lastResponse->getRequestOptions()`.
    let last_request: Arc<Mutex<Option<PhpArray>>> = Arc::default();
    let recorded = Arc::clone(&last_request);
    let calls = AtomicUsize::new(0);
    let client = callback_client(move |_method, _url, options| {
        if calls.fetch_add(1, Ordering::SeqCst) == 0 {
            return Returned::Response(mock_response(&time.to_string(), 200));
        }
        *recorded.lock().unwrap() = Some(options.clone());
        Returned::Response(mock_response(&data, 200))
    });

    let transport = create_transport(Some(client), None, false);
    transport.send(&sms_message).unwrap();

    let options = last_request.lock().unwrap().clone().unwrap();
    let body = symfony_notifier::transport::http_support::text(
        symfony_notifier::transport::http_support::at(&options, "body"),
    );
    let headers = header_lines(&options);
    let signature = headers[4].split(": ").nth(1).unwrap().to_owned();

    let endpoint = "https://eu.api.ovh.com/1.0/sms/serviceName/jobs";
    let to_sign = format!("applicationSecret+consumerKey+POST+{endpoint}+{body}+{time}");
    let sha1 = String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::bin2hex(
        &Sha1::digest(to_sign.as_bytes()),
    ))
    .into_owned();
    assert_eq!(format!("$1${sha1}"), signature);
}

#[test]
fn testInvalidReceiver() {
    let sms_message = sms("invalid_receiver", "lorem ipsum");

    let data = json_encode(&Value::Array(PhpArray::from_iter([
        ("totalCreditsRemoved", Value::Int(0)),
        (
            "invalidReceivers",
            Value::Array(PhpArray::list([Value::from("invalid_receiver")])),
        ),
        ("ids", Value::Array(PhpArray::new())),
        ("validReceivers", Value::Array(PhpArray::new())),
    ])));
    let responses = vec![
        mock_response(
            &php2rs_compatibility_tools::value::clock::time().to_string(),
            200,
        ),
        mock_response(&data, 200),
    ];

    let transport = create_transport(Some(responses_client(responses)), None, false);

    let error = transport.send(&sms_message).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(
        error
            .message()
            .contains("Attempt to send the SMS to invalid receivers: \"invalid_receiver\"")
    );
}

#[test]
fn testSentMessageInfo() {
    let sms_message = sms("0611223344", "lorem ipsum");

    let responses = vec![
        mock_response(
            &php2rs_compatibility_tools::value::clock::time().to_string(),
            200,
        ),
        mock_response(&sent_data(), 200),
    ];

    let transport = create_transport(Some(responses_client(responses)), None, false);
    let sent_message = transport.send(&sms_message).unwrap().unwrap();

    assert_eq!(
        Value::Int(1),
        sent_message.get_info_key("totalCreditsRemoved")
    );
}
