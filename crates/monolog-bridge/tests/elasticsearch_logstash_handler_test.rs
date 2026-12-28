//! Port of Symfony\Bridge\Monolog\Tests\Handler\ElasticsearchLogstashHandlerTest.php
//!
//! The response factory keeps each request; the test checks them after
//! the handler ran. Each formatted record ends with a newline, so the body
//! has an empty line after each record, as upstream's heredocs have.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Handler/ElasticsearchLogstashHandlerTest.php

use std::sync::{Arc, Mutex};

use monolog::formatter::LogstashFormatter;
use monolog::handler::{FormattableHandlerInterface, HandlerInterface};
use monolog::{Level, LevelSpec, LogRecord};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_monolog_bridge::handler::{
    ElasticsearchLogstashHandler, ElasticsearchLogstashOptions,
};
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory, Returned};

use crate::record_factory::RecordFactory;

/// A request the mock client got: method, URL and options.
type Request = (String, String, PhpArray);

/// `new MockHttpClient($responseFactory)` and the requests it gets.
fn mock_client() -> (Arc<MockHttpClient>, Arc<Mutex<Vec<Request>>>) {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&requests);
    let client =
        MockHttpClient::with_factory(ResponseFactory::callback(move |method, url, options| {
            kept.lock().unwrap().push((
                method.to_owned(),
                String::from_utf8_lossy(url).into_owned(),
                options.clone(),
            ));
            Ok(Returned::from(MockResponse::new("", PhpArray::new())))
        }));
    (Arc::new(client), requests)
}

/// `new ElasticsearchLogstashHandler('http://es:9200', 'log', $client,
/// Level::Debug, true, $version)` with `getDefaultFormatter()`.
fn handler(client: Arc<MockHttpClient>, version: &str) -> ElasticsearchLogstashHandler {
    let handler = ElasticsearchLogstashHandler::new(ElasticsearchLogstashOptions {
        endpoint: "http://es:9200".to_owned(),
        index: "log".to_owned(),
        client: Some(client),
        level: LevelSpec::Level(Level::Debug),
        bubble: true,
        elasticsearch_version: version.to_owned(),
    })
    .unwrap();
    handler
        .set_formatter(Arc::new(LogstashFormatter::new(
            "application",
            Some("my hostname"),
            "extra",
            "context",
        )))
        .unwrap();
    handler
}

/// `RecordFactory::create($level, $message, $channel, datetime: ...)`.
fn record(level: Level, message: &str, channel: &str, datetime: &'static str) -> LogRecord {
    RecordFactory {
        level,
        message: message.to_owned(),
        channel: channel.to_owned(),
        datetime: Some(datetime),
        ..RecordFactory::default()
    }
    .create()
}

fn info_record() -> LogRecord {
    record(
        Level::Info,
        "My info message",
        "app",
        "2020-01-01T00:00:00+01:00",
    )
}

const INFO_LINE: &str = r#"{"@timestamp":"2020-01-01T00:00:00.000000+01:00","@version":1,"host":"my hostname","message":"My info message","type":"application","channel":"app","level":"INFO","monolog_level":200}"#;

/// The one request the handler sent, checked as the response factory does:
/// `POST http://es:9200/_bulk`, the body, and the JSON content type.
fn assert_single_request(requests: &Mutex<Vec<Request>>, body: &str) {
    let requests = requests.lock().unwrap();
    assert_eq!(1, requests.len());
    let (method, url, options) = &requests[0];
    assert_eq!("POST", method);
    assert_eq!("http://es:9200/_bulk", url);
    assert_eq!(Some(&Value::from(body)), options.get(&Key::from("body")));
    let content_type = match options.get(&Key::from("normalized_headers")) {
        Some(Value::Array(headers)) => match headers.get(&Key::from("content-type")) {
            Some(Value::Array(values)) => values.get(&Key::Int(0)).cloned(),
            _ => None,
        },
        _ => None,
    };
    assert_eq!(
        Some(Value::from("Content-Type: application/json")),
        content_type
    );
}

#[test]
fn testHandle() {
    let (client, requests) = mock_client();
    let handler = handler(client, "1.0.0");

    handler.handle(info_record()).unwrap();

    assert_single_request(
        &requests,
        &format!("{{\"index\":{{\"_index\":\"log\",\"_type\":\"_doc\"}}}}\n{INFO_LINE}\n\n"),
    );
}

#[test]
fn testHandleWithElasticsearch8() {
    let (client, requests) = mock_client();
    let handler = handler(client, "8.0.0");

    handler.handle(info_record()).unwrap();

    assert_single_request(
        &requests,
        &format!("{{\"index\":{{\"_index\":\"log\"}}}}\n{INFO_LINE}\n\n"),
    );
}

#[test]
fn testHandleBatch() {
    let (client, requests) = mock_client();
    let handler = handler(client, "1.0.0");

    handler
        .handle_batch(vec![
            info_record(),
            record(
                Level::Warning,
                "My second message",
                "php",
                "2020-01-01T00:00:01+01:00",
            ),
        ])
        .unwrap();

    let header = r#"{"index":{"_index":"log","_type":"_doc"}}"#;
    let second = r#"{"@timestamp":"2020-01-01T00:00:01.000000+01:00","@version":1,"host":"my hostname","message":"My second message","type":"application","channel":"php","level":"WARNING","monolog_level":300}"#;
    assert_single_request(
        &requests,
        &format!("{header}\n{INFO_LINE}\n\n{header}\n{second}\n\n"),
    );
}
