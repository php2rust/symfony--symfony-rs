//! Upstream: symfony/sms-proxima-notifier Tests/SmsProximaTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_sms_proxima_notifier::{SmsProximaOptions, SmsProximaTransport};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;
use symfony_notifier::test::http::{
    Returned, callback_client, header_lines, json_body, mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, options, sms, sms_with};
use symfony_notifier::transport::TransportInterface;

fn transport() -> SmsProximaTransport {
    SmsProximaTransport::new("my-token", "BOUTIQUE", None, None).unwrap()
}

#[test]
fn testToString() {
    assert_eq!(
        "sms-proxima://sms-proxima.com?from=BOUTIQUE",
        transport().to_string()
    );
}

#[test]
fn testSupportsOnlySmsMessage() {
    let transport = transport();

    assert!(transport.supports(&*sms("+33612345678", "Hello")));
    assert!(!transport.supports(&*chat("Hello")));
}

#[test]
fn testOptionsToArray() {
    let options = SmsProximaOptions::default()
        .sandbox(true)
        .stop(false)
        .idempotency_key("uuid-1234")
        .time_to_send("2026-12-25 10:00");

    assert_same_array(
        PhpArray::from_iter([
            ("sandbox", Value::Int(1)),
            ("stop", Value::Int(0)),
            ("idempotencyKey", Value::from("uuid-1234")),
            ("timeToSend", Value::from("2026-12-25 10:00")),
        ]),
        options.to_array(),
    );
}

#[test]
fn testOptionsGetRecipientIdReturnsNull() {
    assert_eq!(None, SmsProximaOptions::default().recipient_id());
}

/// Not in upstream's tests: the request body and headers of the options.
#[test]
fn the_options_are_sent() {
    let client = callback_client(|_, _, options| {
        let lines = header_lines(options);
        assert!(lines.contains(&"Authorization: Bearer my-token".to_owned()));
        assert!(lines.contains(&"Idempotency-Key: uuid-1234".to_owned()));
        let expected = PhpArray::from_iter([
            ("to", Value::from("+33612345678")),
            ("sender", Value::from("SHOP")),
            ("message", Value::from("Hello")),
            ("stop", Value::Int(0)),
            ("sandbox", Value::Int(1)),
        ]);
        assert!(Value::Array(expected).identical(&json_body(options)));

        Returned::Response(mock_response("{}", 200))
    });
    let options = options(
        SmsProximaOptions::default()
            .sandbox(true)
            .stop(false)
            .idempotency_key("uuid-1234"),
    );

    let sent_message = SmsProximaTransport::new("my-token", "BOUTIQUE", Some(client), None)
        .unwrap()
        .send(&sms_with("+33612345678", "Hello", "SHOP", Some(options)))
        .unwrap()
        .unwrap();

    assert_eq!(Some(""), sent_message.get_message_id().as_deref());
}

/// Not in upstream's tests.
#[test]
fn an_error_reply_gives_a_transport_exception() {
    let client = responses_client(vec![
        mock_response(r#"{"message":"No credits","code":"E7"}"#, 402),
        mock_response("{}", 500),
    ]);
    let transport = SmsProximaTransport::new("my-token", "BOUTIQUE", Some(client), None).unwrap();

    for message in [
        "Unable to send the SMS: \"No credits\" (E7).",
        "Unable to send the SMS: \"Unknown error\" (500).",
    ] {
        let error = transport.send(&sms("+33612345678", "Hello")).unwrap_err();
        assert_eq!(message, error.message());
    }
}
