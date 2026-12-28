//! Upstream: symfony/http-client Tests/Messenger/PingWebhookMessageHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_client::messenger::{PingWebhookMessage, PingWebhookMessageHandler};
use php2rs_rustfony_http_client::mock_http_client::{FactoryItem, Returned};
use php2rs_rustfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};

use crate::http_client_test_case::expect_exception;
use crate::php::assoc;

/// `new MockHttpClient([function ($method, $url) { ... }])`: checks the
/// request and answers with `a response` and `info`.
fn client(info: PhpArray) -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::sequence([FactoryItem::Callback(
        Arc::new(move |method: &str, url: &[u8], _: &PhpArray| {
            assert_eq!("POST", method);
            assert_eq!(b"https://endpoint.com/key", url);

            Ok(Returned::from(MockResponse::new(
                "a response",
                info.clone(),
            )))
        }),
    )]))
}

#[test]
fn testSuccessfulPing() {
    let handler = PingWebhookMessageHandler::new(client(PhpArray::new()));
    let response = handler
        .invoke(&PingWebhookMessage::new("POST", "https://endpoint.com/key"))
        .unwrap();

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(
        b"a response",
        response.get_content(true).unwrap().as_bytes()
    );
    assert_eq!(
        Value::from("https://endpoint.com/key"),
        response.get_info(Some("url"))
    );
}

#[test]
fn testPingErrorThrowsException() {
    let handler = PingWebhookMessageHandler::new(client(assoc([("http_code", Value::Int(404))])));

    expect_exception(
        handler.invoke(&PingWebhookMessage::new("POST", "https://endpoint.com/key")),
        "Symfony\\Component\\HttpClient\\Exception\\ClientException",
    );
}

#[test]
fn testPingErrorDoesNotThrowException() {
    let handler = PingWebhookMessageHandler::new(client(assoc([("http_code", Value::Int(404))])));
    let response = handler
        .invoke(&PingWebhookMessage::new("POST", "https://endpoint.com/key").with_throw(false))
        .unwrap();

    assert_eq!(404, response.get_status_code().unwrap());
    assert_eq!(
        b"a response",
        response.get_content(false).unwrap().as_bytes()
    );
    assert_eq!(
        Value::from("https://endpoint.com/key"),
        response.get_info(Some("url"))
    );
}
