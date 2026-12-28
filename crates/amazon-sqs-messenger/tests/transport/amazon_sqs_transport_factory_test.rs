//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Tests\Transport\AmazonSqsTransportFactoryTest.php.
//!
//! Upstream: symfony/amazon-sqs-messenger Tests/Transport/AmazonSqsTransportFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_amazon_sqs_messenger::transport::AmazonSqsTransportFactory;
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory};
use symfony_messenger::Envelope;
use symfony_messenger::transport::TransportFactoryInterface;
use symfony_messenger::transport::serialization::Serializer;

use crate::support::std_class;

#[test]
fn testSupportsOnlySqsTransports() {
    let factory = AmazonSqsTransportFactory::default();
    let none = PhpArray::new();

    assert!(factory.supports("sqs://localhost", &none));
    assert!(factory.supports(
        "https://sqs.us-east-2.amazonaws.com/123456789012/ab1-MyQueue-A2BCDEF3GHI4",
        &none
    ));
    assert!(factory.supports(
        "https://sqs.cn-north-1.amazonaws.com.cn/123456789012/ab1-MyQueue-A2BCDEF3GHI4",
        &none
    ));
    assert!(factory.supports(
        "https://sqs.eusc-de-east-1.amazonaws.eu/123456789012/ab1-MyQueue-A2BCDEF3GHI4",
        &none
    ));
    assert!(!factory.supports(
        "https://sqs.us-east-2.notamazon.com/123456789012/queue",
        &none
    ));
    assert!(!factory.supports(
        "https://sqs.us-east-2.amazonaws.evil.com/123456789012/queue",
        &none
    ));
    assert!(!factory.supports(
        "https://sqs.us-east-2.amazonaws.co.uk/123456789012/queue",
        &none
    ));
    assert!(!factory.supports("redis://localhost", &none));
    assert!(!factory.supports("invalid-dsn", &none));
}

#[test]
fn testCustomHttpClient() {
    let http_client = Arc::new(MockHttpClient::new(ResponseFactory::None, None));
    let factory = AmazonSqsTransportFactory::new(None, Some(Arc::clone(&http_client) as _));

    let transport = factory
        .create_transport(
            "https://sqs.us-east-2.amazonaws.com/1111/messages?access_key=KEY&secret_key=SECRET",
            &PhpArray::new(),
            Arc::new(Serializer::create().unwrap()),
        )
        .unwrap();

    assert_eq!(0, http_client.get_requests_count());
    transport
        .send(Envelope::new(std_class(), Vec::new()))
        .unwrap();

    // 1 query to check queueExists, 1 query to sendMessage
    assert_eq!(2, http_client.get_requests_count());
}
