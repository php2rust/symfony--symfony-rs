//! Port of `Tests/Server/TransportTest.php`.
//!
//! Upstream: symfony/webhook Tests/Server/TransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_webhook::Subscriber;
use php2rs_rustfony_webhook::server::{
    RequestConfiguratorInterface, Transport, TransportInterface,
};
use symfony_http_client::http_options::HttpOptions;
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory, Returned};
use symfony_http_client::response::mock_response::MockResponse;
use symfony_remote_event::RemoteEvent;

/// `$this->createStub(RequestConfiguratorInterface::class)`.
struct StubConfigurator;

impl RequestConfiguratorInterface for StubConfigurator {
    fn configure(
        &self,
        _event: &RemoteEvent,
        _secret: &str,
        _options: &mut HttpOptions,
    ) -> php2rs_rustfony_webhook::Result<()> {
        Ok(())
    }
}

#[test]
fn test_subscriber_url_is_not_a_uri_template() {
    let requested_url = Arc::new(Mutex::new(None::<String>));
    let recorded = Arc::clone(&requested_url);
    let client =
        MockHttpClient::with_factory(ResponseFactory::callback(move |_method, url, _options| {
            *recorded.lock().unwrap_or_else(PoisonError::into_inner) =
                Some(String::from_utf8_lossy(url).into_owned());

            Ok(Returned::from(MockResponse::new("", PhpArray::new())))
        }));
    let configurator = Arc::new(StubConfigurator);

    let transport = Transport::new(
        Arc::new(client),
        configurator.clone(),
        configurator.clone(),
        configurator,
    );
    transport
        .send(
            &Subscriber::new("https://example.com/hook?token={secret}", "signing-secret")
                .expect("a subscriber"),
            &RemoteEvent::new("order.paid", "42", PhpArray::new()),
        )
        .expect("sent");

    assert_eq!(
        Some("https://example.com/hook?token=%7Bsecret%7D".to_owned()),
        *requested_url.lock().unwrap_or_else(PoisonError::into_inner)
    );
}
