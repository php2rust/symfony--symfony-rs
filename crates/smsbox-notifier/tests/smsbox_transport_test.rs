//! Upstream: symfony/smsbox-notifier Tests/SmsboxTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_smsbox_notifier::enums::{Day, Encoding, Mode, Strategy};
use php2rs_rustfony_smsbox_notifier::{SmsboxOptions, SmsboxTransport};
use rstest::rstest;
use symfony_clock::test::ClockSensitiveTrait;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, mock_client, mock_response, recording_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::{at, text};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> SmsboxTransport {
    SmsboxTransport::new(
        "apikey",
        Mode::Standard,
        Strategy::Marketing,
        None,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0(
    "smsbox://api.smsbox.pro?mode=Standard&strategy=4",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: SmsboxTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("+33612345678", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsboxTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsboxTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SmsboxTransport,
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

/// A client that checks the request and replies `$reply`.
fn checking_client(expected_body: &'static str, reply: &'static str) -> SharedHttpClient {
    callback_client(move |method, url, request| {
        assert_eq!("POST", method);
        assert_eq!("https://api.smsbox.pro/1.1/api.php", url);
        assert_eq!(expected_body, text(at(request, "body")));

        Returned::Response(mock_response(reply, 200))
    })
}

fn either_message() -> &'static str {
    "Either Symfony\\Component\\Notifier\\Bridge\\Smsbox\\SmsboxOptions::dateTime() or Symfony\\Component\\Notifier\\Bridge\\Smsbox\\SmsboxOptions::date() and Symfony\\Component\\Notifier\\Bridge\\Smsbox\\SmsboxOptions::hour() must be called, but not both."
}

#[test]
fn testBasicQuerySucceded() {
    let message = sms("+33612345678", "Hello!");
    let client = checking_client(
        "dest=%2B33612345678&msg=Hello%21&id=1&usage=symfony&mode=Standard&strategy=4",
        "OK 12345678",
    );

    let transport = create_transport(Some(client));
    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("12345678".to_owned()), sent_message.get_message_id());
}

#[test]
fn testBasicQueryFailed() {
    let message = sms("+33612345678", "Hello!");
    let client = checking_client(
        "dest=%2B33612345678&msg=Hello%21&id=1&usage=symfony&mode=Standard&strategy=4",
        "ERROR 02",
    );

    let transport = create_transport(Some(client));
    let error = transport.send(&message).unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(
        error
            .message()
            .contains("Unable to send the SMS: \"ERROR 02\" (400).")
    );
}

#[test]
fn testQuerySuccededWithOptions() {
    let client = checking_client(
        "max_parts=5&coding=unicode&callback=1&dest=%2B33612345678&msg=Hello%21&id=1&usage=symfony&mode=Standard&strategy=4&day_min=1&day_max=3",
        "OK 12345678",
    );

    let transport = create_transport(Some(client));
    let options = SmsboxOptions::default()
        .max_parts(5)
        .unwrap()
        .coding(Encoding::Unicode)
        .days_min_max(Day::Monday, Day::Wednesday)
        .unwrap()
        .callback(true);

    let message = sms_with("+33612345678", "Hello!", "", Some(Arc::new(options)));
    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("12345678".to_owned()), sent_message.get_message_id());
}

#[test]
fn testQueryDateTime() {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time("2023-12-26").unwrap();

    let client = checking_client(
        "dest=%2B33612345678&msg=Hello%21&id=1&usage=symfony&mode=Standard&strategy=4&date=05%2F12%2F2025&heure=19%3A00",
        "OK 12345678",
    );

    let date_time = DateTimeImmutable::create_from_format(
        "d/m/Y H:i",
        "05/12/2025 18:00",
        Some(&DateTimeZone::new("UTC").unwrap()),
    )
    .unwrap();

    let transport = create_transport(Some(client));

    let options = SmsboxOptions::default().date_time(&date_time).unwrap();

    let message = sms_with("+33612345678", "Hello!", "", Some(Arc::new(options)));
    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("12345678".to_owned()), sent_message.get_message_id());
}

#[test]
fn testQueryVariable() {
    let client = checking_client(
        "dest=0612345678%3Btye%25d44%25%25d44%25t%3Be%25d59%25%25d44%25fe&msg=Hello+%251%25+%252%25&id=1&usage=symfony&mode=Standard&strategy=4&personnalise=1",
        "OK 12345678",
    );

    let transport = create_transport(Some(client));

    let options = SmsboxOptions::default().variable(PhpArray::list([
        Value::from("tye,,t"),
        Value::from("e;,fe"),
    ]));

    let message = sms_with("0612345678", "Hello %1% %2%", "", Some(Arc::new(options)));
    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("12345678".to_owned()), sent_message.get_message_id());
}

#[test]
fn testSmsboxOptionsInvalidDateTimeAndDate() {
    let date_time = DateTimeImmutable::new("+1 day", None).unwrap();

    let error = SmsboxOptions::default()
        .mode(Mode::Expert)
        .sender("SENDER")
        .strategy(Strategy::Marketing)
        .date_time(&date_time)
        .unwrap()
        .date(&date_time.format("d/m/Y"))
        .unwrap_err();

    assert!(error.is_a("InvalidArgumentException"));
    assert_eq!(either_message(), error.message());
}

#[test]
fn testSmsboxInvalidPhoneNumber() {
    let client = callback_client(|_, _, _| Returned::Response(mock_response("", 200)));

    let smsbox_options = SmsboxOptions::default()
        .mode(Mode::Expert)
        .sender("SENDER")
        .strategy(Strategy::Marketing);
    let transport = create_transport(Some(client));

    let message = sms_with(
        "+336123456789000000",
        "Hello",
        "",
        Some(Arc::new(smsbox_options)),
    );
    let error = transport.send(&message).unwrap_err();

    assert!(error.is_a("InvalidArgumentException"));
    assert!(error.message().contains("Invalid phone number"));
}

const EXPERT: &str =
    "dest=%2B33612345678&msg=Hello%21&id=1&usage=symfony&mode=Expert&strategy=4&origine=";

/// Sends with a transport in the expert mode, and gives the `origine`.
fn expert_origine(message: &SharedMessage) -> String {
    let (client, requests) = recording_client(|_, _, _| mock_response("OK 12345678", 200));
    SmsboxTransport::new(
        "apikey",
        Mode::Expert,
        Strategy::Marketing,
        Some("SENDER"),
        Some(client),
        None,
    )
    .unwrap()
    .send(message)
    .unwrap();

    requests.body().strip_prefix(EXPERT).unwrap().to_owned()
}

#[test]
fn testExpertModeSendsSender() {
    assert_eq!("SENDER", expert_origine(&sms("+33612345678", "Hello!")));
}

#[test]
fn testExpertModeFromOptionsSendsSender() {
    let client = checking_client(
        "mode=Expert&dest=%2B33612345678&msg=Hello%21&id=1&usage=symfony&strategy=4&origine=OPTSENDER",
        "OK 12345678",
    );
    let smsbox_options = SmsboxOptions::default()
        .mode(Mode::Expert)
        .sender("OPTSENDER");

    create_transport(Some(client))
        .send(&sms_with(
            "+33612345678",
            "Hello!",
            "",
            Some(Arc::new(smsbox_options)),
        ))
        .unwrap();
}

#[test]
fn testExpertModeSendsSenderOfMessage() {
    let message = sms_with("+33612345678", "Hello!", "MSGSENDER", None);

    assert_eq!("MSGSENDER", expert_origine(&message));
}

#[test]
fn testExpertModeSendsSenderOfOptionsBeforeSenderOfMessage() {
    let message = sms_with(
        "+33612345678",
        "Hello!",
        "MSGSENDER",
        Some(Arc::new(SmsboxOptions::default().sender("OPTSENDER"))),
    );

    assert_eq!("OPTSENDER", expert_origine(&message));
}

#[test]
fn testStandardModeDoesNotSendSenderOfMessage() {
    let client = checking_client(
        "dest=%2B33612345678&msg=Hello%21&id=1&usage=symfony&mode=Standard&strategy=4",
        "OK 12345678",
    );

    create_transport(Some(client))
        .send(&sms_with("+33612345678", "Hello!", "MSGSENDER", None))
        .unwrap();
}

/// A message with one value for its placeholders.
fn with_variable(phone: &str, subject: &str, value: &str) -> SharedMessage {
    let smsbox_options = SmsboxOptions::default().variable(PhpArray::list([Value::from(value)]));
    sms_with(phone, subject, "", Some(Arc::new(smsbox_options)))
}

#[test]
fn testQueryVariableIgnoresNumbersOutsidePlaceholders() {
    let client = checking_client(
        "dest=0612345678%3Bshipped&msg=Order+1234%3A+%251%25&id=1&usage=symfony&mode=Standard&strategy=4&personnalise=1",
        "OK 12345678",
    );

    let sent = create_transport(Some(client))
        .send(&with_variable("0612345678", "Order 1234: %1%", "shipped"))
        .unwrap()
        .unwrap();

    assert_eq!(Some("12345678".to_owned()), sent.get_message_id());
}

#[test]
fn testQueryVariableWithoutPlaceholder() {
    let error = create_transport(None)
        .send(&with_variable("0612345678", "Hello", "foo"))
        .unwrap_err();

    assert!(error.is_a("InvalidArgumentException"));
    assert!(
        error.message().contains("Expected 0 variable, got 1."),
        "{error}"
    );
}
