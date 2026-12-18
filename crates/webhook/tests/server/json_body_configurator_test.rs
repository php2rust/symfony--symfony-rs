//! Port of `Tests/Server/JsonBodyConfiguratorTest.php`.
//!
//! Upstream: symfony/webhook Tests/Server/JsonBodyConfiguratorTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{PhpArray, PhpString, Value};
use rstest::{fixture, rstest};
use symfony_http_client::http_options::HttpOptions;
use symfony_remote_event::RemoteEvent;
use symfony_serializer::{Context, SerializerInterface};
use symfony_webhook::server::{
    JsonBodyConfigurator, PayloadSerializerInterface, RequestConfiguratorInterface,
};

#[fixture]
fn payload() -> PhpArray {
    let mut payload = PhpArray::new();
    payload.insert("foo", Value::from("bar"));
    payload
}

#[fixture]
fn http_options() -> HttpOptions {
    let mut headers = PhpArray::new();
    headers.insert("Webhook-Event", Value::from("event-name"));
    headers.insert("Webhook-Id", Value::from("event-id"));
    let mut options = HttpOptions::new();
    options.set_headers(headers);
    options
}

/// `$this->createMock(PayloadSerializerInterface::class)`: records the
/// payloads; gives `''` (a mock's default string).
#[derive(Default)]
struct MockPayloadSerializer {
    payloads: Mutex<Vec<PhpArray>>,
}

impl PayloadSerializerInterface for MockPayloadSerializer {
    fn serialize(&self, payload: &PhpArray) -> symfony_webhook::Result<PhpString> {
        self.payloads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(payload.clone());
        Ok(PhpString::from(""))
    }
}

#[rstest]
fn test_payload_with_payload_serializer(payload: PhpArray, mut http_options: HttpOptions) {
    let payload_serializer = Arc::new(MockPayloadSerializer::default());

    let configurator = JsonBodyConfigurator::new(
        Arc::clone(&payload_serializer) as Arc<dyn PayloadSerializerInterface>
    );
    configurator
        .configure(
            &RemoteEvent::new("event-name", "event-id", payload.clone()),
            "s3cr3t",
            &mut http_options,
        )
        .expect("configured");

    assert_eq!(
        vec![payload],
        *payload_serializer
            .payloads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    );
}

/// `$this->createMock(SerializerInterface::class)`: records the calls;
/// `serialize()` gives `{"foo": "bar"}`.
#[derive(Default)]
struct MockSerializer {
    calls: Mutex<Vec<(Value, String)>>,
}

impl SerializerInterface for MockSerializer {
    fn serialize(
        &self,
        data: &Value,
        format: &str,
        _context: &Context,
    ) -> symfony_serializer::Result<PhpString> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((data.clone(), format.to_owned()));
        Ok(PhpString::from("{\"foo\": \"bar\"}"))
    }

    fn deserialize(
        &self,
        _data: &Value,
        _ty: &str,
        _format: &str,
        _context: &Context,
    ) -> symfony_serializer::Result<Value> {
        Ok(Value::Null)
    }
}

#[rstest]
fn test_payload_with_serializer(payload: PhpArray, mut http_options: HttpOptions) {
    let payload_encoder = Arc::new(MockSerializer::default());

    let configurator = JsonBodyConfigurator::with_serializer(
        Arc::clone(&payload_encoder) as Arc<dyn SerializerInterface>
    );
    configurator
        .configure(
            &RemoteEvent::new("event-name", "event-id", payload.clone()),
            "s3cr3t",
            &mut http_options,
        )
        .expect("configured");

    assert_eq!(
        (
            vec![(Value::Array(payload), "json".to_owned())],
            Some(Value::from("{\"foo\": \"bar\"}"))
        ),
        (
            payload_encoder
                .calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
            http_options.to_array().get(&"body".into()).cloned()
        )
    );
}
