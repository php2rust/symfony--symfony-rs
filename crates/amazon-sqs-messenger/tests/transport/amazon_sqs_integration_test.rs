//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Tests\Transport\AmazonSqsIntegrationTest.php.
//!
//! The tests need an SQS service (for example localstack) at
//! `MESSENGER_SQS_DSN` and `MESSENGER_SQS_FIFO_QUEUE_DSN`, and skip with a
//! note on stderr without one.
//!
//! Upstream: symfony/amazon-sqs-messenger Tests/Transport/AmazonSqsIntegrationTest.php

use std::thread;
use std::time::{Duration, Instant};

use async_aws_core::Configuration;
use async_aws_sqs::SqsClient;
use async_aws_sqs::input::{GetQueueUrlRequest, PurgeQueueRequest};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, url};
use php2rs_rustfony_amazon_sqs_messenger::transport::{
    Connection, ConnectionInterface, SqsMessage,
};

use crate::support::{DUMMY_MESSAGE, map};

#[test]
fn testConnectionSendToFifoQueueAndGet() {
    let Ok(dsn) = std::env::var("MESSENGER_SQS_FIFO_QUEUE_DSN") else {
        eprintln!("The \"MESSENGER_SQS_FIFO_QUEUE_DSN\" environment variable is required.");
        return;
    };

    execute(&dsn);
}

#[test]
fn testConnectionSendAndGet() {
    let Ok(dsn) = std::env::var("MESSENGER_SQS_DSN") else {
        eprintln!("The \"MESSENGER_SQS_DSN\" environment variable is required.");
        return;
    };

    execute(&dsn);
}

#[test]
fn testConnectionSendBatchAndGet() {
    let Ok(dsn) = std::env::var("MESSENGER_SQS_DSN") else {
        eprintln!("The \"MESSENGER_SQS_DSN\" environment variable is required.");
        return;
    };

    execute_batch(&dsn);
}

#[test]
fn testConnectionSendBatchToFifoQueueAndGet() {
    let Ok(dsn) = std::env::var("MESSENGER_SQS_FIFO_QUEUE_DSN") else {
        eprintln!("The \"MESSENGER_SQS_FIFO_QUEUE_DSN\" environment variable is required.");
        return;
    };

    execute_batch(&dsn);
}

fn headers() -> PhpArray {
    map(vec![
        ("type", Value::from(DUMMY_MESSAGE)),
        (DUMMY_MESSAGE, Value::from("special")),
    ])
}

fn execute(dsn: &str) {
    let connection = Connection::from_dsn(
        dsn,
        &map(vec![("visibility_timeout", Value::Int(1))]),
        None,
        None,
    )
    .unwrap();
    connection.setup().unwrap();
    clear_sqs(dsn);

    connection
        .send(&SqsMessage {
            body: PhpString::from("{\"message\": \"Hi\"}"),
            headers: headers(),
            ..SqsMessage::default()
        })
        .unwrap();
    let message_sent_at = Instant::now();
    assert_eq!(1, connection.get_message_count().unwrap());

    let mut wait = 0;
    let encoded = loop {
        let encoded = connection.get(1).unwrap();
        if encoded.is_some() || wait >= 200 {
            break encoded.expect("a message");
        }
        wait += 1;
        thread::sleep(Duration::from_micros(5000));
    };

    assert_eq!(PhpString::from("{\"message\": \"Hi\"}"), encoded[0].body);
    assert_eq!(headers(), encoded[0].headers);

    wait_until_elapsed(1.0, message_sent_at);
    connection.keepalive(&encoded[0].id, None).unwrap();
    wait_until_elapsed(2.0, message_sent_at);
    assert_eq!(
        0,
        connection.get_message_count().unwrap(),
        "The queue should be empty since visibility timeout was extended"
    );
    connection.delete(&encoded[0].id).unwrap();
}

fn execute_batch(dsn: &str) {
    let connection = Connection::from_dsn(dsn, &PhpArray::new(), None, None).unwrap();
    connection.setup().unwrap();
    clear_sqs(dsn);

    let body = |i: i64| PhpString::from(format!("{{\"message\": \"Hi {i}\"}}"));
    let messages: Vec<(Key, SqsMessage)> = (0..12)
        .map(|i| {
            (
                Key::Int(i),
                SqsMessage {
                    body: body(i),
                    headers: headers(),
                    ..SqsMessage::default()
                },
            )
        })
        .collect();

    assert!(connection.send_batch(&messages).unwrap().is_empty());
    assert_eq!(12, connection.get_message_count().unwrap());

    let mut bodies = Vec::new();
    let mut wait = 0;
    while bodies.len() < 12 && wait < 200 {
        wait += 1;
        for encoded in connection.get(1).unwrap().unwrap_or_default() {
            assert_eq!(headers(), encoded.headers);
            connection.delete(&encoded.id).unwrap();
            bodies.push(encoded.body);
        }
    }

    let mut expected: Vec<PhpString> = (0..12).map(body).collect();
    let path = dsn.split('?').next().unwrap_or_default();
    if path.strip_suffix(".fifo").is_none() {
        // the order is free: both sides sorted the same way
        bodies.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
        expected.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    }
    assert_eq!(expected, bodies);
}

fn wait_until_elapsed(seconds: f64, since: Instant) {
    let wait_time = seconds - since.elapsed().as_secs_f64();
    if wait_time > 0.0 {
        thread::sleep(Duration::from_secs_f64(wait_time));
    }
}

fn clear_sqs(dsn: &str) {
    let url = url::parse_url(dsn.as_bytes()).unwrap();
    let host = String::from_utf8_lossy(url.host.as_deref().unwrap_or_default()).into_owned();
    let port = url.port.unwrap_or_default();
    let path = String::from_utf8_lossy(url.path.as_deref().unwrap_or_default()).into_owned();
    let endpoint = format!("http://{host}:{port}");
    let client = SqsClient::new(
        Configuration::from_options([("endpoint", Some(endpoint.as_str()))]),
        None,
        None,
        None,
    )
    .unwrap();
    let queue_url = client
        .get_queue_url(&GetQueueUrlRequest {
            queue_name: Some(path.trim_start_matches('/').to_owned()),
            ..GetQueueUrlRequest::default()
        })
        .unwrap()
        .get_queue_url()
        .unwrap();
    client
        .purge_queue(&PurgeQueueRequest {
            queue_url,
            ..PurgeQueueRequest::default()
        })
        .unwrap()
        .resolve(None)
        .unwrap();
}
