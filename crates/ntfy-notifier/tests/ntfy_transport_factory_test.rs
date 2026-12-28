//! Upstream: symfony/ntfy-notifier Tests/NtfyTransportFactoryTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_ntfy_notifier::NtfyTransportFactory;
use rstest::{fixture, rstest};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};
use symfony_http_client::MockHttpClient;
use symfony_http_client::mock_http_client::{FactoryItem, ResponseFactory};
use symfony_notifier::event::SentMessageEvent;
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;
use symfony_notifier::test::http::json_response;
use symfony_notifier::test::messages::push;
use symfony_notifier::transport::{
    ConfigurableTransport as _, Dsn, TransportFactoryInterface as _,
};

#[fixture]
fn factory() -> NtfyTransportFactory {
    NtfyTransportFactory::default()
}

#[rstest]
#[case::d0("ntfy://ntfy.sh/test", "ntfy://user:password@default/test")]
#[case::d1("ntfy://ntfy.sh/test", "ntfy://:password@default/test")]
#[case::d2(
    "ntfy://ntfy.sh:8888/test",
    "ntfy://user:password@default:8888/test?secureHttp=off"
)]
fn testCreate(factory: NtfyTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "ntfy://default/test")]
#[case::d1(false, "somethingElse://default/test")]
fn testSupports(factory: NtfyTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://default/test", None)]
fn testUnsupportedSchemeException(
    factory: NtfyTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[test]
fn testSecureHttpOption() {
    let cases = [
        ("", true),
        ("secureHttp=1", true),
        ("secureHttp=on", true),
        ("secureHttp=0", false),
        ("secureHttp=", false),
        ("secureHttp=off", false),
        ("secureHttp=Off", false),
        ("secureHttp=FALSE", false),
    ];

    for (query, secure_http) in cases {
        let transport = NtfyTransportFactory::default()
            .create_ntfy(&Dsn::new(&format!("ntfy://user:password@default/test?{query}")).unwrap())
            .unwrap();
        // `(new \ReflectionProperty(AbstractTransport::class, 'ssl'))->getValue($transport)`.
        let scheme = if secure_http { "https" } else { "http" };
        assert_eq!(
            scheme,
            transport.abstract_transport().http_scheme(),
            "{query}"
        );
    }
}

#[test]
fn testCreateUsesGivenHttpClientAndDispatcher() {
    let client = Arc::new(MockHttpClient::new(
        ResponseFactory::sequence([FactoryItem::Response(json_response(
            &Value::Array(PhpArray::from_iter([("id", Value::from("2BYIwRmvBKcv"))])),
            200,
        ))]),
        None,
    ));
    let dispatcher = Arc::new(EventDispatcher::new());
    let sent_messages: Arc<Mutex<Vec<Option<String>>>> = Arc::default();
    let sent = Arc::clone(&sent_messages);
    dispatcher
        .add_listener(
            SentMessageEvent::CLASS,
            Listener::closure(move |event, _, _| {
                if let Some(event) = event.downcast_mut::<SentMessageEvent>() {
                    sent.lock()
                        .unwrap()
                        .push(event.get_message().get_message_id());
                }
                Ok(())
            }),
            0,
        )
        .unwrap();

    let transport = NtfyTransportFactory::new(Some(dispatcher), Some(client.clone()))
        .create(&Dsn::new("ntfy://host.test/test").unwrap())
        .unwrap();
    let sent_message = transport
        .send(&push("Hello", "World", None))
        .unwrap()
        .unwrap();

    assert_eq!(1, client.get_requests_count());
    assert_eq!(
        Some("2BYIwRmvBKcv".to_owned()),
        sent_message.get_message_id()
    );
    // `assertSame([$sentMessage], $sentMessages)`: the one sent message.
    assert_eq!(
        vec![sent_message.get_message_id()],
        *sent_messages.lock().unwrap()
    );
}
