//! Upstream: symfony/lox24-notifier Tests/Lox24TransportTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_lox24_notifier::{Lox24Options, Lox24Transport, Type, VoiceLanguage};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, header_lines, json_body, json_response, mock_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, push, sms, sms_with};
use symfony_notifier::test::{TestOptions, transport_test_case as test_case};
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

/// `REQUEST_HEADERS`, as `Name: value` lines.
const REQUEST_HEADERS: [&str; 4] = [
    "X-LOX24-AUTH-TOKEN: user:token",
    "Accept: application/json",
    "Content-Type: application/json",
    "User-Agent: LOX24 Symfony Notifier",
];

/// `REQUEST_BODY`.
fn request_body() -> PhpArray {
    PhpArray::from_iter([
        ("sender_id", Value::from("testFrom2")),
        ("phone", Value::from("+1411111111")),
        ("text", Value::from("test text")),
        ("is_text_deleted", Value::Bool(false)),
        ("delivery_at", Value::Int(0)),
        ("service_code", Value::from("direct")),
    ])
}

fn create_transport(client: Option<SharedHttpClient>) -> Lox24Transport {
    let transport = Lox24Transport::new(
        "user",
        "token",
        "sender",
        PhpArray::from_iter([("type", Value::from("voice"))]),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

/// `new Lox24Transport('user', 'token', $from, $options, $client)`.
fn transport(
    from: &str,
    dsn_options: PhpArray,
    client: Option<SharedHttpClient>,
) -> Lox24Transport {
    Lox24Transport::new("user", "token", from, dsn_options, client, None).unwrap()
}

/// `mockHttpClient($bodyOverride, [], $responseStatus, $responseContent)`:
/// checks the method, the URL, the headers and the JSON body.
fn mock_http_client(
    body_override: &[(&str, Value)],
    response_status: i64,
    response_content: Value,
) -> SharedHttpClient {
    // `array_merge(self::REQUEST_BODY, $bodyOverride)`.
    let mut body = request_body();
    for (key, value) in body_override {
        body.insert(*key, value.clone());
    }
    let body = Value::Array(body);

    callback_client(move |method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.lox24.eu/sms", url);
        let headers = header_lines(options);
        for expected_header in REQUEST_HEADERS {
            assert!(
                headers.iter().any(|header| header == expected_header),
                "Header '{expected_header}' not found in request's headers"
            );
        }
        // `assertJsonStringEqualsJsonString()`: the decoded values are
        // equal, whatever the key order.
        let sent = json_body(options);
        assert!(
            php2rs_compatibility_tools::value::compare::loose_equals(&body, &sent),
            "{body:?} != {sent:?}"
        );

        Returned::Response(json_response(&response_content, response_status))
    })
}

fn uuid() -> Value {
    Value::Array(PhpArray::from_iter([("uuid", Value::from("123456"))]))
}

fn sms_with_options(options_: Lox24Options) -> SharedMessage {
    sms_with("+1411111111", "test text", "", Some(options(options_)))
}

#[rstest]
#[case::d0("lox24://host.test?from=sender&type=voice", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: Lox24Transport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("+33611223344", "Hello World!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: Lox24Transport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello World!"), create_transport(None))]
#[case::d1(push("subject", "content", None), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: Lox24Transport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello World!"), create_transport(None))]
#[case::d1(push("subject", "content", None), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: Lox24Transport,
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
fn testSupportWithNotSmsMessage() {
    let transport = transport("testFrom", PhpArray::new(), None);
    // `$this->createStub(MessageInterface::class)`.
    let message = dummy();
    assert!(!transport.supports(message.as_ref()));
}

#[test]
fn testSupportWithNotLox24Options() {
    let transport = transport("testFrom", PhpArray::new(), None);
    // `$this->createStub(MessageOptionsInterface::class)`.
    let message = sms_with("test", "test", "", Some(options(TestOptions::default())));
    assert!(!transport.supports(message.as_ref()));
}

#[test]
fn testSendWithInvalidMessageType() {
    let transport = transport("testFrom", PhpArray::new(), None);
    let message = dummy();
    let error = transport.send(&message).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\UnsupportedMessageTypeException"));
}

#[test]
fn testMessageFromNotEmpty() {
    let client = mock_http_client(&[], 201, uuid());

    let transport = transport("testFrom", PhpArray::new(), Some(client));
    let message = sms_with("+1411111111", "test text", "testFrom2", None);
    transport.send(&message).unwrap();
}

#[test]
fn testMessageFromEmpty() {
    let client = mock_http_client(&[("sender_id", Value::from("testFrom"))], 201, uuid());
    let transport = transport("testFrom", PhpArray::new(), Some(client));
    let message = sms("+1411111111", "test text");
    transport.send(&message).unwrap();
}

#[test]
fn testMessageFromInvalid() {
    let transport = transport("???????", PhpArray::new(), None);
    let message = sms("+1411111111", "test text");
    let error = transport.send(&message).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert!(
        error.message().contains(
            "From\" number \"???????\" is not a valid phone number, shortcode, or alphanumeric sender ID."
        ),
        "{error}"
    );
}

#[test]
fn testOptionIsTextDeleted() {
    let client = mock_http_client(
        &[
            ("sender_id", Value::from("testFrom")),
            ("is_text_deleted", Value::Bool(true)),
        ],
        201,
        uuid(),
    );
    let transport = transport("testFrom", PhpArray::new(), Some(client));

    let options = Lox24Options::default().delete_text_after_sending(true);
    transport.send(&sms_with_options(options)).unwrap();
}

#[test]
fn testOptionDeliveryAtGreaterThanZero() {
    let client = mock_http_client(
        &[
            ("sender_id", Value::from("testFrom")),
            ("delivery_at", Value::Int(1_000_000_000)),
        ],
        201,
        uuid(),
    );
    let transport = transport("testFrom", PhpArray::new(), Some(client));

    let at = DateTimeImmutable::new("now", None)
        .unwrap()
        .set_timestamp(1_000_000_000);
    let options = Lox24Options::default().delivery_at(Some(&at));
    transport.send(&sms_with_options(options)).unwrap();
}

#[test]
fn testOptionVoiceLanguageSpanish() {
    let client = mock_http_client(
        &[
            ("sender_id", Value::from("testFrom")),
            ("service_code", Value::from("text2speech")),
            ("voice_lang", Value::from("ES")),
        ],
        201,
        uuid(),
    );
    let transport = transport("testFrom", PhpArray::new(), Some(client));

    let options = Lox24Options::default()
        .voice_language(VoiceLanguage::Spanish)
        .r#type(Type::Voice);
    transport.send(&sms_with_options(options)).unwrap();
}

#[test]
fn testOptionVoiceLanguageAuto() {
    let client = mock_http_client(
        &[
            ("sender_id", Value::from("testFrom")),
            ("service_code", Value::from("text2speech")),
        ],
        201,
        uuid(),
    );
    let transport = transport("testFrom", PhpArray::new(), Some(client));

    let options = Lox24Options::default()
        .voice_language(VoiceLanguage::Auto)
        .r#type(Type::Voice);
    transport.send(&sms_with_options(options)).unwrap();
}

#[test]
fn testOptionType() {
    let client = mock_http_client(&[("sender_id", Value::from("testFrom"))], 201, uuid());

    let transport = transport(
        "testFrom",
        PhpArray::from_iter([("type", Value::from("voice"))]),
        Some(client),
    );

    let options = Lox24Options::default().r#type(Type::Sms);
    transport.send(&sms_with_options(options)).unwrap();
}

#[test]
fn testOptionCallbackData() {
    let client = mock_http_client(
        &[
            ("sender_id", Value::from("testFrom")),
            ("callback_data", Value::from("callback_data")),
        ],
        201,
        uuid(),
    );

    let transport = transport(
        "testFrom",
        PhpArray::from_iter([("type", Value::from("voice"))]),
        Some(client),
    );

    let options = Lox24Options::default().callback_data(Some("callback_data"));
    transport.send(&sms_with_options(options)).unwrap();
}

#[test]
fn testResponseStatusCodeNotEqual201() {
    let violation = Value::Array(PhpArray::from_iter([
        ("propertyPath", Value::from("service_code")),
        (
            "message",
            Value::from("Service's code is invalid or unavailable."),
        ),
        ("code", Value::from("c1051bb4-d103-4f74-8988-acbcafc7fdc3")),
    ]));
    let client = mock_http_client(
        &[("sender_id", Value::from("testFrom"))],
        400,
        Value::Array(PhpArray::from_iter([
            (
                "type",
                Value::from("https://tools.ietf.org/html/rfc2616#section-10"),
            ),
            ("title", Value::from("An error occurred")),
            (
                "detail",
                Value::from("service_code: Service's code is invalid or unavailable."),
            ),
            ("violations", Value::Array(PhpArray::list([violation]))),
        ])),
    );

    let transport = transport("testFrom", PhpArray::new(), Some(client));

    let error = transport
        .send(&sms("+1411111111", "test text"))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(
        error.message().contains(
            "Unable to send the SMS: \"service_code: Service's code is invalid or unavailable.\"."
        ),
        "{error}"
    );
}
