//! Port of `Tests/Server/HeadersConfiguratorTest.php`.
//!
//! Upstream: symfony/webhook Tests/Server/HeadersConfiguratorTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_webhook::server::{
    HeadersConfigurator, RequestConfiguratorInterface, SignatureFormat,
};
use symfony_http_client::http_options::HttpOptions;
use symfony_remote_event::RemoteEvent;

use crate::signatures::clock;

fn configured(configurator: &HeadersConfigurator) -> PhpArray {
    let mut options = HttpOptions::new();
    configurator
        .configure(
            &RemoteEvent::new("event-name", "event-id", PhpArray::new()),
            "s3cr3t",
            &mut options,
        )
        .expect("configured");
    match options.to_array().get(&"headers".into()) {
        Some(Value::Array(headers)) => headers.clone(),
        other => panic!("the headers, got {other:?}"),
    }
}

#[test]
fn test_without_clock_the_timestamp_is_the_current_time() {
    let headers = configured(&HeadersConfigurator::default());

    assert_eq!(
        Some(&Value::from("event-name")),
        headers.get(&"Webhook-Event".into())
    );
    assert_eq!(
        Some(&Value::from("event-id")),
        headers.get(&"Webhook-Id".into())
    );
    let Some(Value::String(timestamp)) = headers.get(&"Webhook-Timestamp".into()) else {
        panic!("a timestamp");
    };
    let timestamp: i64 = String::from_utf8_lossy(timestamp.as_bytes())
        .parse()
        .expect("an int");
    assert!(timestamp <= php2rs_compatibility_tools::value::clock::time());
}

#[test]
fn test_the_timestamp_comes_from_the_clock() {
    let headers = configured(&HeadersConfigurator::default().with_clock(clock(1_674_087_231)));

    assert_eq!(
        Some(&Value::from("1674087231")),
        headers.get(&"Webhook-Timestamp".into())
    );
}

#[test]
fn test_the_event_header_is_not_sent_in_standard_format() {
    let headers =
        configured(&HeadersConfigurator::default().with_format(SignatureFormat::Standard));

    assert_eq!(None, headers.get(&"Webhook-Event".into()));
    assert_eq!(
        Some(&Value::from("event-id")),
        headers.get(&"Webhook-Id".into())
    );
}

#[test]
fn test_the_event_header_is_still_sent_in_transitional_format() {
    let headers =
        configured(&HeadersConfigurator::default().with_format(SignatureFormat::Transitional));

    assert_eq!(
        Some(&Value::from("event-name")),
        headers.get(&"Webhook-Event".into())
    );
}
