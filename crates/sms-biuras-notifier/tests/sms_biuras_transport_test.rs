//! Upstream: symfony/sms-biuras-notifier Tests/SmsBiurasTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_sms_biuras_notifier::SmsBiurasTransport;
use rstest::rstest;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_http_client::{MockBody, MockHttpClient, MockResponse};
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, mock_client, mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::at;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> SmsBiurasTransport {
    SmsBiurasTransport::new(
        "uid",
        "api_key",
        "from",
        true,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0(
    "smsbiuras://savitarna.smsbiuras.lt?from=from&test_mode=1",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: SmsBiurasTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsBiurasTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsBiurasTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SmsBiurasTransport,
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

#[rstest]
#[case::d0(1, true)]
#[case::d1(0, false)]
fn testTestMode(#[case] expected: i64, #[case] test_mode: bool) {
    let message = sms("0037012345678", "Hello World");

    let client = callback_client(move |method, url, options| {
        assert_eq!("GET", method);
        assert_eq!(
            format!(
                "https://savitarna.smsbiuras.lt/api?uid=uid&apikey=api_key&message=Hello%20World&from=from&test={expected}&to=0037012345678"
            ),
            url
        );
        let Value::Array(query) = at(options, "query") else {
            panic!("no query");
        };
        assert!(Value::Int(expected).identical(at(query, "test")));

        Returned::Response(mock_response("OK: 519545", 200))
    });
    let transport =
        SmsBiurasTransport::new("uid", "api_key", "from", test_mode, Some(client), None).unwrap();

    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("519545".to_owned()), sent_message.get_message_id());
}

fn failure_client(case: &str) -> SharedHttpClient {
    match case {
        "unreachable_server" => Arc::new(MockHttpClient::new(
            ResponseFactory::callback(|_, url, _| {
                let error = format!(
                    "Could not resolve host for \"{}\".",
                    String::from_utf8_lossy(url)
                );
                Ok(Returned::Response(MockResponse::new(
                    "",
                    PhpArray::from_iter([("error", Value::from(error))]),
                )))
            }),
            None,
        )),
        _ => responses_client(vec![MockResponse::new(
            MockBody::pieces([""]),
            PhpArray::from_iter([("http_code", Value::from(200))]),
        )]),
    }
}

#[rstest]
#[case::unreachable_server("unreachable_server")]
#[case::success_body_read_failure("success_body_read_failure")]
fn testSendFailureDoesNotExposeCredentials(#[case] case: &str) {
    let transport = SmsBiurasTransport::new(
        "uid",
        "secretApiKey",
        "from",
        true,
        Some(failure_client(case)),
        None,
    )
    .unwrap();

    let error = transport
        .send(&sms("0037012345678", "testMessage"))
        .expect_err("The transport should have thrown.");
    assert!(
        error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"),
        "{}: {}",
        error.class_name(),
        error.message()
    );
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = current {
        assert!(!e.to_string().contains("secretApiKey"), "{e}");
        current = e.source();
    }
}
