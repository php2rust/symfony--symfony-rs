//! Port of Symfony\Component\Notifier\Bridge\AmazonSns\Tests\AmazonSnsTransportTest.php.
//!
//! Upstream: symfony/amazon-sns-notifier Tests/AmazonSnsTransportTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_aws_core::configuration::Configuration;
use async_aws_core::exception::Result as AwsResult;
use async_aws_core::test::ResultMockFactory;
use async_aws_sns::SnsClient;
use async_aws_sns::result::{PublishData, PublishResponse};
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_amazon_sns_notifier::{AmazonSnsOptions, AmazonSnsTransport, SnsApi};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::mock_client;
use symfony_notifier::test::messages::{chat_with, dummy, sms, sms_with};
use symfony_notifier::test::{TestOptions, transport_test_case as test_case};
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

/// `(new AmazonSnsTransport(new SnsClient(['region' => 'eu-west-3']),
/// $client ?? new MockHttpClient()))->setHost('host.test')`.
fn create_transport(client: Option<SharedHttpClient>) -> AmazonSnsTransport {
    let sns_client = SnsClient::new(
        Configuration::from_options([("region", Some("eu-west-3"))]),
        None,
        None,
        None,
    )
    .unwrap();
    let transport = AmazonSnsTransport::new(
        Arc::new(sns_client),
        Some(client.unwrap_or_else(mock_client)),
        None,
    );
    transport.set_host(Some("host.test"));
    transport
}

/// `new ChatMessage($subject, new AmazonSnsOptions($topic))`.
fn sns_chat(subject: &str, topic: &str) -> SharedMessage {
    chat_with(
        subject,
        Arc::new(AmazonSnsOptions::new(topic, PhpArray::new())),
    )
}

#[rstest]
#[case::d0("sns://host.test?region=eu-west-3", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: AmazonSnsTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0601020304", "Hello!"), create_transport(None))]
#[case::d1(sns_chat("Hello", "my-topic"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: AmazonSnsTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(dummy(), create_transport(None))]
#[case::d1(
    chat_with("hello", Arc::new(TestOptions::default())),
    create_transport(None)
)]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: AmazonSnsTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(dummy(), create_transport(None))]
#[case::d1(
    chat_with("hello", Arc::new(TestOptions::default())),
    create_transport(None)
)]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: AmazonSnsTransport,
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
fn testSmsMessageWithFrom() {
    let transport = create_transport(None);

    let error = transport
        .send(&sms_with("0600000000", "test", "foo", None))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "The \"Symfony\\Component\\Notifier\\Bridge\\AmazonSns\\AmazonSnsTransport\" transport does not support \"from\" in \"Symfony\\Component\\Notifier\\Message\\SmsMessage\".",
        error.message()
    );
}

/// `$this->getMockBuilder(SnsClient::class)->setConstructorArgs([[]])`
/// whose `publish()` expects one call with `$expected` and returns a
/// `PublishResponse` mock with the message id `messageId`.
struct MockSnsClient {
    configuration: Configuration,
    expected: PhpArray,
    calls: AtomicUsize,
    inputs: Mutex<Vec<PhpArray>>,
}

impl MockSnsClient {
    fn new(expected: PhpArray) -> Arc<Self> {
        Arc::new(Self {
            configuration: Configuration::create(&PhpArray::new()).unwrap(),
            expected,
            calls: AtomicUsize::new(0),
            inputs: Mutex::new(Vec::new()),
        })
    }

    /// `->expects($this->once())`.
    fn assert_called_once(&self) {
        assert_eq!(1, self.calls.load(Ordering::SeqCst));
        let inputs = self.inputs.lock().unwrap();
        assert!(
            loose_equals(
                &Value::Array(self.expected.clone()),
                &Value::Array(inputs[0].clone())
            ),
            "publish() was called with {:?}",
            inputs[0]
        );
    }
}

impl SnsApi for MockSnsClient {
    fn publish(&self, input: &PhpArray) -> AwsResult<PublishResponse> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inputs.lock().unwrap().push(input.clone());
        Ok(ResultMockFactory::create::<PublishResponse>(PublishData {
            message_id: Some("messageId".to_owned()),
            ..PublishData::default()
        }))
    }

    fn get_configuration(&self) -> &Configuration {
        &self.configuration
    }
}

/// An array of string values.
fn strings(pairs: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, Value::from(*value));
    }
    array
}

#[test]
fn testSmsMessageOptions() {
    let sns_mock = MockSnsClient::new(strings(&[
        ("PhoneNumber", "0600000000"),
        ("Message", "test"),
    ]));

    let transport = AmazonSnsTransport::new(Arc::clone(&sns_mock) as Arc<dyn SnsApi>, None, None);
    let sent = transport.send(&sms("0600000000", "test")).unwrap();

    sns_mock.assert_called_once();
    assert_eq!(Some("messageId".to_owned()), sent.unwrap().get_message_id());
}

#[test]
fn testChatMessageOptions() {
    let sns_mock = MockSnsClient::new(strings(&[
        ("TopicArn", "my-topic"),
        ("Subject", "subject"),
        ("Message", "Hello World !"),
    ]));

    let options = AmazonSnsOptions::new("my-topic", PhpArray::new()).subject("subject");

    let transport = AmazonSnsTransport::new(Arc::clone(&sns_mock) as Arc<dyn SnsApi>, None, None);
    let sent = transport
        .send(&chat_with("Hello World !", Arc::new(options)))
        .unwrap();

    sns_mock.assert_called_once();
    assert_eq!(Some("messageId".to_owned()), sent.unwrap().get_message_id());
}
