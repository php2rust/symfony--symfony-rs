//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Tests\Transport\ConnectionTest.php.
//!
//! `assertEquals()` of two connections compares their configuration,
//! queue URL and client (its configuration and HTTP client), as
//! `Connection`'s `PartialEq` does. The mocked responses are those of
//! async-aws/sqs 2 (JSON), the version the port follows.
//!
//! Upstream: symfony/amazon-sqs-messenger Tests/Transport/ConnectionTest.php

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_aws_core::exception::Result as AwsResult;
use async_aws_core::test::result_mock_factory::ResultMockFactory;
use async_aws_core::waiter::WaiterState;
use async_aws_core::{Configuration, SharedHttpClient, SharedLogger};
use async_aws_sqs::SqsClient;
use async_aws_sqs::enums::{message_system_attribute_name, queue_attribute_name};
use async_aws_sqs::result::{
    GetQueueUrlData, GetQueueUrlResult, QueueExistsWaiter, ReceiveMessageData,
    ReceiveMessageResult, SendMessageBatchData, SendMessageBatchResult, SendMessageData,
    SendMessageResult,
};
use async_aws_sqs::value_object::{BatchResultErrorEntry, Message, MessageAttributeValue};
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, clock, json};
use php2rs_rustfony_amazon_sqs_messenger::transport::{
    Connection, ConnectionInterface, SqsApi, SqsMessage,
};
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_http_client::chunk::ErrorChunk;
use symfony_http_client::contracts::{Chunk, HttpClientInterface, Response, ResponseStream};
use symfony_http_client::exception::{Exception as HttpClientException, Result as HttpResult};
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory};
use symfony_http_client::response::mock_response::MockResponse;
use symfony_messenger::exception::Throwable;

use crate::support::{Expect, MockSqsClient, MockStsClient, lock, map, map_value};

const INVALID_ARGUMENT: &str = "InvalidArgumentException";
const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";
const HTTP_EXCEPTION: &str = "AsyncAws\\Core\\Exception\\Http\\HttpException";
const NETWORK_EXCEPTION: &str = "AsyncAws\\Core\\Exception\\Http\\NetworkException";

const MY_QUEUE: &str = "https://sqs.us-east-2.amazonaws.com/123456789012/MyQueue";

/// `new MockHttpClient()`.
fn mock_http_client() -> SharedHttpClient {
    Arc::new(MockHttpClient::new(ResponseFactory::None, None))
}

/// `new SqsClient($configuration, null, $httpClient)`.
fn sqs_client(configuration: Vec<(&str, Value)>, http_client: &SharedHttpClient) -> SqsClient {
    SqsClient::new(
        Configuration::create(&map(configuration)).unwrap(),
        None,
        Some(Arc::clone(http_client)),
        None,
    )
    .unwrap()
}

/// `new Connection($configuration, $client, $queueUrl)`.
fn connection(
    configuration: Vec<(&str, Value)>,
    client: Arc<dyn SqsApi>,
    queue_url: Option<&str>,
) -> Connection {
    Connection::new(
        &map(configuration),
        Some(client),
        queue_url.map(str::to_owned),
    )
    .unwrap()
}

/// `new Connection($configuration, new SqsClient($clientConfiguration,
/// null, $httpClient), $queueUrl)`.
fn expected(
    configuration: Vec<(&str, Value)>,
    client_configuration: Vec<(&str, Value)>,
    http_client: &SharedHttpClient,
    queue_url: Option<&str>,
) -> Connection {
    connection(
        configuration,
        Arc::new(sqs_client(client_configuration, http_client)),
        queue_url,
    )
}

/// `Connection::fromDsn($dsn, $options, $httpClient)`.
fn from_dsn(dsn: &str, options: Vec<(&str, Value)>, http_client: &SharedHttpClient) -> Connection {
    Connection::from_dsn(dsn, &map(options), Some(Arc::clone(http_client)), None).unwrap()
}

/// `Connection::fromDsn($dsn, $options)`, failing.
fn from_dsn_error(dsn: &str, options: &PhpArray) -> Throwable {
    Connection::from_dsn(dsn, options, None, None).unwrap_err()
}

fn null() -> Value {
    Value::Null
}

fn s(value: &str) -> Value {
    Value::from(value)
}

/// `['region' => $region, 'accessKeyId' => null, 'accessKeySecret' => null]`.
fn anonymous(region: &str) -> Vec<(&str, Value)> {
    vec![
        ("region", s(region)),
        ("accessKeyId", null()),
        ("accessKeySecret", null()),
    ]
}

#[test]
fn testExtraOptions() {
    let mut options = PhpArray::new();
    options.push(s("extra_key")).unwrap();
    let e = from_dsn_error("sqs://default/queue", &options);
    assert!(e.is_a(INVALID_ARGUMENT));
}

#[test]
fn testExtraParamsInQuery() {
    let e = from_dsn_error(
        "sqs://default/queue?extra_param=some_value",
        &PhpArray::new(),
    );
    assert!(e.is_a(INVALID_ARGUMENT));
}

#[test]
fn testConfigureWithCredentials() {
    let aws_key = "some_aws_access_key_value";
    let aws_secret = "some_aws_secret_value";
    let region = "eu-west-1";
    let http_client = mock_http_client();
    assert_eq!(
        expected(
            vec![("queue_name", s("queue"))],
            vec![
                ("region", s(region)),
                ("accessKeyId", s(aws_key)),
                ("accessKeySecret", s(aws_secret)),
            ],
            &http_client,
            None,
        ),
        from_dsn(
            "sqs://default/queue",
            vec![
                ("access_key", s(aws_key)),
                ("secret_key", s(aws_secret)),
                ("region", s(region)),
            ],
            &http_client,
        )
    );
}

#[test]
fn testConfigureWithTemporaryCredentials() {
    let aws_key = "some_aws_access_key_value";
    let aws_secret = "some_aws_secret_value";
    let session_token = "some_aws_sessionToken";
    let region = "eu-west-1";
    let http_client = mock_http_client();
    assert_eq!(
        expected(
            vec![("queue_name", s("queue"))],
            vec![
                ("region", s(region)),
                ("accessKeyId", s(aws_key)),
                ("accessKeySecret", s(aws_secret)),
                ("sessionToken", s(session_token)),
            ],
            &http_client,
            None,
        ),
        from_dsn(
            "sqs://default/queue",
            vec![
                ("access_key", s(aws_key)),
                ("secret_key", s(aws_secret)),
                ("session_token", s(session_token)),
                ("region", s(region)),
            ],
            &http_client,
        )
    );
}

#[test]
fn testFromInvalidDsn() {
    let e = from_dsn_error("sqs://", &PhpArray::new());
    assert!(e.is_a(INVALID_ARGUMENT));
    assert_eq!(
        PhpString::from("The given Amazon SQS DSN is invalid."),
        e.message()
    );
}

#[test]
fn testFromDsn() {
    let http_client = mock_http_client();
    assert_eq!(
        expected(
            vec![("queue_name", s("queue"))],
            anonymous("eu-west-1"),
            &http_client,
            None
        ),
        from_dsn("sqs://default/queue", vec![], &http_client)
    );
}

#[test]
fn testDsnPrecedence() {
    let http_client = mock_http_client();
    assert_eq!(
        expected(
            vec![("queue_name", s("queue_dsn"))],
            vec![
                ("region", s("us-east-2")),
                ("accessKeyId", s("key_dsn")),
                ("accessKeySecret", s("secret_dsn")),
            ],
            &http_client,
            None,
        ),
        from_dsn(
            "sqs://key_dsn:secret_dsn@default/queue_dsn?region=us-east-2",
            vec![
                ("region", s("eu-west-3")),
                ("queue_name", s("queue_options")),
                ("access_key", s("key_option")),
                ("secret_key", s("secret_option")),
            ],
            &http_client,
        )
    );
}

#[test]
fn testZeroQueueNameInDsn() {
    let http_client = mock_http_client();
    assert_eq!(
        from_dsn("sqs://default", vec![("queue_name", s("0"))], &http_client),
        from_dsn("sqs://default/0", vec![], &http_client)
    );
}

#[test]
fn testQueueNameDefault() {
    let http_client = mock_http_client();
    assert_eq!(
        expected(
            vec![("queue_name", s("messages"))],
            vec![
                ("region", s("us-east-2")),
                ("accessKeyId", s("key_dsn")),
                ("accessKeySecret", s("secret_dsn")),
            ],
            &http_client,
            None,
        ),
        from_dsn(
            "sqs://key_dsn:secret_dsn@default/?region=us-east-2",
            vec![
                ("region", s("eu-west-3")),
                ("access_key", s("key_option")),
                ("secret_key", s("secret_option")),
            ],
            &http_client,
        )
    );
}

#[test]
fn testFromDsnWithRegion() {
    let http_client = mock_http_client();
    assert_eq!(
        expected(
            vec![("queue_name", s("queue"))],
            anonymous("us-west-2"),
            &http_client,
            None
        ),
        from_dsn("sqs://default/queue?region=us-west-2", vec![], &http_client)
    );
}

/// The expected connection of a DSN that is a queue URL.
fn queue_url_connection(
    region: &str,
    endpoint: &str,
    http_client: &SharedHttpClient,
) -> Connection {
    let mut client = vec![("region", s(region)), ("endpoint", s(endpoint))];
    client.extend(anonymous(region).into_iter().skip(1));
    expected(
        vec![
            ("queue_name", s("ab1-MyQueue-A2BCDEF3GHI4")),
            ("account", s("123456789012")),
        ],
        client,
        http_client,
        Some(&format!("{endpoint}/123456789012/ab1-MyQueue-A2BCDEF3GHI4")),
    )
}

#[test]
fn testFromDsnAsQueueUrl() {
    let http_client = mock_http_client();
    assert_eq!(
        queue_url_connection(
            "us-east-2",
            "https://sqs.us-east-2.amazonaws.com",
            &http_client
        ),
        from_dsn(
            "https://sqs.us-east-2.amazonaws.com/123456789012/ab1-MyQueue-A2BCDEF3GHI4",
            vec![],
            &http_client
        )
    );
}

#[test]
fn testFromDsnWithNonComPartitionDetectsRegionAutomatically() {
    let http_client = mock_http_client();
    assert_eq!(
        queue_url_connection(
            "eusc-de-east-1",
            "https://sqs.eusc-de-east-1.amazonaws.eu",
            &http_client
        ),
        from_dsn(
            "https://sqs.eusc-de-east-1.amazonaws.eu/123456789012/ab1-MyQueue-A2BCDEF3GHI4",
            vec![],
            &http_client
        )
    );
}

#[test]
fn testFromDsnWithChinaPartitionDetectsRegionAutomatically() {
    let http_client = mock_http_client();
    assert_eq!(
        queue_url_connection(
            "cn-north-1",
            "https://sqs.cn-north-1.amazonaws.com.cn",
            &http_client
        ),
        from_dsn(
            "https://sqs.cn-north-1.amazonaws.com.cn/123456789012/ab1-MyQueue-A2BCDEF3GHI4",
            vec![],
            &http_client
        )
    );
}

/// The expected connection of the queue `queue` at a custom endpoint.
fn endpoint_connection(endpoint: Option<&str>, http_client: &SharedHttpClient) -> Connection {
    let mut client = vec![("region", s("eu-west-1"))];
    if let Some(endpoint) = endpoint {
        client.push(("endpoint", s(endpoint)));
    }
    client.extend(anonymous("eu-west-1").into_iter().skip(1));
    expected(vec![("queue_name", s("queue"))], client, http_client, None)
}

#[test]
fn testFromDsnWithCustomEndpoint() {
    let http_client = mock_http_client();
    assert_eq!(
        endpoint_connection(Some("https://localhost"), &http_client),
        from_dsn("sqs://localhost/queue", vec![], &http_client)
    );
}

#[test]
fn testFromDsnWithSslMode() {
    let http_client = mock_http_client();
    assert_eq!(
        endpoint_connection(Some("http://localhost"), &http_client),
        from_dsn(
            "sqs://localhost/queue?sslmode=disable",
            vec![],
            &http_client
        )
    );
}

#[test]
fn testFromDsnWithSslModeOnDefault() {
    let http_client = mock_http_client();
    assert_eq!(
        endpoint_connection(None, &http_client),
        from_dsn("sqs://default/queue?sslmode=disable", vec![], &http_client)
    );
}

#[test]
fn testFromDsnWithSsl() {
    let http_client = mock_http_client();
    assert_eq!(
        endpoint_connection(Some("http://localhost"), &http_client),
        from_dsn("sqs://localhost/queue?ssl=false", vec![], &http_client)
    );
}

#[test]
fn testFromDsnWithSslTakingPrecedenceOverSslMode() {
    let http_client = mock_http_client();
    assert_eq!(
        endpoint_connection(Some("https://localhost"), &http_client),
        from_dsn(
            "sqs://localhost/queue?ssl=true&sslmode=disable",
            vec![],
            &http_client
        )
    );
}

#[test]
fn testFromDsnWithInvalidSsl() {
    let e = from_dsn_error("sqs://localhost/queue?ssl=nope", &PhpArray::new());
    assert!(e.is_a(INVALID_ARGUMENT), "{}", e.class());
    assert_eq!(
        PhpString::from(
            "Invalid value for the \"ssl\" option of the \"sqs\" DSN, expected a boolean."
        ),
        e.message()
    );
}

#[test]
fn testFromDsnWithCustomEndpointAndPort() {
    let http_client = mock_http_client();
    assert_eq!(
        endpoint_connection(Some("https://localhost:1234"), &http_client),
        from_dsn("sqs://localhost:1234/queue", vec![], &http_client)
    );
}

/// `['account' => '213', 'queue_name' => 'queue', 'buffer_size' => 1,
/// 'wait_time' => 5, 'auto_setup' => false]`.
fn options_connection(http_client: &SharedHttpClient) -> Connection {
    expected(
        vec![
            ("account", s("213")),
            ("queue_name", s("queue")),
            ("buffer_size", Value::Int(1)),
            ("wait_time", Value::Int(5)),
            ("auto_setup", Value::Bool(false)),
        ],
        anonymous("eu-west-1"),
        http_client,
        None,
    )
}

#[test]
fn testFromDsnWithOptions() {
    let http_client = mock_http_client();
    assert_eq!(
        options_connection(&http_client),
        from_dsn(
            "sqs://default/213/queue",
            vec![
                ("buffer_size", Value::Int(1)),
                ("wait_time", Value::Int(5)),
                ("auto_setup", Value::Bool(false)),
            ],
            &http_client,
        )
    );
}

#[test]
fn testFromDsnWithQueryOptions() {
    let http_client = mock_http_client();
    assert_eq!(
        options_connection(&http_client),
        from_dsn(
            "sqs://default/213/queue?buffer_size=1&wait_time=5&auto_setup=0",
            vec![],
            &http_client,
        )
    );
}

#[test]
fn testFromDsnWithQueueNameOption() {
    let http_client = mock_http_client();

    assert_eq!(
        expected(
            vec![("queue_name", s("queue"))],
            anonymous("eu-west-1"),
            &http_client,
            None
        ),
        from_dsn(
            "sqs://default",
            vec![("queue_name", s("queue"))],
            &http_client
        )
    );

    assert_eq!(
        expected(
            vec![("queue_name", s("queue"))],
            anonymous("eu-west-1"),
            &http_client,
            None
        ),
        from_dsn(
            "sqs://default/queue",
            vec![("queue_name", s("queue_ignored"))],
            &http_client
        )
    );
}

#[test]
fn testFromDsnWithAccountAndEndpointOption() {
    let http_client = mock_http_client();

    let mut client = vec![("endpoint", s("https://custom-endpoint.tld"))];
    client.extend(anonymous("eu-west-1"));
    assert_eq!(
        expected(
            vec![("account", Value::Int(12345))],
            client,
            &http_client,
            None
        ),
        from_dsn(
            "sqs://default",
            vec![
                ("endpoint", s("https://custom-endpoint.tld")),
                ("account", Value::Int(12345)),
            ],
            &http_client
        )
    );
}

/// `expectExceptionMessageMatches('|' . $prefix . '|')`.
fn assert_message_starts_with(e: &Throwable, prefix: &str) {
    assert!(e.is_a(INVALID_ARGUMENT), "{}", e.class());
    let message = e.message().to_string_lossy().into_owned();
    assert!(message.starts_with(prefix), "{message}");
}

#[test]
fn testFromDsnWithInvalidQueryString() {
    let e = from_dsn_error("sqs://default?foo=foo", &PhpArray::new());
    assert_message_starts_with(
        &e,
        "Unknown option found in DSN: [foo]. Allowed options are [buffer_size, ",
    );
}

#[test]
fn testFromDsnWithInvalidOption() {
    let e = from_dsn_error("sqs://default", &map(vec![("bar", s("bar"))]));
    assert_message_starts_with(
        &e,
        "Unknown option found: [bar]. Allowed options are [buffer_size, ",
    );
}

#[test]
fn testFromDsnWithInvalidQueryStringAndOption() {
    let e = from_dsn_error("sqs://default?foo=foo", &map(vec![("bar", s("bar"))]));
    assert_message_starts_with(
        &e,
        "Unknown option found: [bar]. Allowed options are [buffer_size, ",
    );
}

#[rstest]
#[case::visibility_timeout_abc(
    "visibility_timeout=abc",
    "Option \"visibility_timeout\" of the Amazon SQS Messenger transport must be an integer."
)]
#[case::visibility_timeout_empty(
    "visibility_timeout=",
    "Option \"visibility_timeout\" of the Amazon SQS Messenger transport must be an integer."
)]
#[case::wait_time_abc(
    "wait_time=abc",
    "Option \"wait_time\" of the Amazon SQS Messenger transport must be an integer."
)]
#[case::buffer_size_abc(
    "buffer_size=abc",
    "Option \"buffer_size\" of the Amazon SQS Messenger transport must be an integer."
)]
#[case::retry_delay_abc(
    "retry_delay=abc",
    "Option \"retry_delay\" of the Amazon SQS Messenger transport must be an integer."
)]
#[case::delete_on_rejection_nope(
    "delete_on_rejection=nope",
    "Option \"delete_on_rejection\" of the Amazon SQS Messenger transport must be a boolean."
)]
#[case::auto_setup_nope(
    "auto_setup=nope",
    "Option \"auto_setup\" of the Amazon SQS Messenger transport must be a boolean."
)]
fn testFromDsnWithInvalidQueryOptionValues(#[case] query: &str, #[case] message: &str) {
    let e = from_dsn_error(&format!("sqs://default/queue?{query}"), &PhpArray::new());
    assert!(
        e.is_a(INVALID_ARGUMENT),
        "\"{query}\" should have been rejected."
    );
    assert_eq!(PhpString::from(message), e.message());
}

#[test]
fn testFromDsnWithInvalidOptionValues() {
    let e = from_dsn_error(
        "sqs://default/queue",
        &map(vec![("visibility_timeout", Value::Float(1.5))]),
    );
    assert!(e.is_a(INVALID_ARGUMENT));
    assert_eq!(
        PhpString::from(
            "Option \"visibility_timeout\" of the Amazon SQS Messenger transport must be an integer."
        ),
        e.message()
    );
}

/// `new Message(['MessageId' => $id, 'Body' => 'this is a test'])`.
fn test_message(id: &str) -> Message {
    Message {
        message_id: Some(id.to_owned()),
        body: Some("this is a test".to_owned()),
        ..Message::default()
    }
}

/// `ResultMockFactory::create(ReceiveMessageResult::class, ['Messages' => $messages])`.
fn receive_result(messages: Vec<Message>) -> ReceiveMessageResult {
    ResultMockFactory::create::<ReceiveMessageResult>(ReceiveMessageData { messages })
}

/// `ResultMockFactory::create(GetQueueUrlResult::class, ['QueueUrl' => $url])`.
fn queue_url_result(url: &str) -> GetQueueUrlResult {
    ResultMockFactory::create::<GetQueueUrlResult>(GetQueueUrlData {
        queue_url: Some(url.to_owned()),
    })
}

/// `->method('getQueueUrl')->willReturnMap([[['QueueName' => 'queue',
/// 'QueueOwnerAWSAccountId' => 123], $result]])`.
fn with_queue_url_map(client: &Arc<MockSqsClient>) {
    client.answer("getQueueUrl", |args| {
        let expected = map(vec![
            ("QueueName", s("queue")),
            ("QueueOwnerAWSAccountId", Value::Int(123)),
        ]);
        assert!(loose_equals(
            &Value::Array(expected),
            &Value::Array(args.clone())
        ));
        Ok(queue_url_result(MY_QUEUE))
    });
}

/// `receiveMessage()` called with `$expectedArgs` in turn, giving the
/// results in turn (`willReturnCallback()` over `$series`).
fn with_receive_series(client: &Arc<MockSqsClient>, max: i64, results: Vec<ReceiveMessageResult>) {
    let mut results: std::collections::VecDeque<ReceiveMessageResult> = results.into();
    client.answer("receiveMessage", move |args| {
        let expected = map(vec![
            ("QueueUrl", s(MY_QUEUE)),
            ("VisibilityTimeout", null()),
            ("MaxNumberOfMessages", Value::Int(max)),
            (
                "MessageAttributeNames",
                Value::Array(PhpArray::list([s("All")])),
            ),
            (
                "MessageSystemAttributeNames",
                Value::Array(PhpArray::list([s("All")])),
            ),
            ("WaitTimeSeconds", Value::Int(20)),
        ]);
        assert_eq!(expected, *args);
        Ok(results.pop_front().expect("one more series entry"))
    });
}

#[test]
fn testKeepGettingPendingMessages() {
    let client = MockSqsClient::new();
    with_queue_url_map(&client);
    with_receive_series(
        &client,
        9,
        vec![
            receive_result(vec![
                test_message("1"),
                test_message("2"),
                test_message("3"),
            ]),
            receive_result(vec![]),
        ],
    );
    client.on("receiveMessage", Expect::exactly(2));

    let connection = connection(
        vec![
            ("queue_name", s("queue")),
            ("account", Value::Int(123)),
            ("auto_setup", Value::Bool(false)),
        ],
        client.client(),
        None,
    );
    assert!(connection.get(1).unwrap().is_some());
    assert!(connection.get(1).unwrap().is_some());
    assert!(connection.get(1).unwrap().is_some());
    assert!(connection.get(1).unwrap().is_none());
}

#[test]
fn testGetUsesMaxOfFetchSizeAndConfiguredBufferSize() {
    let client = MockSqsClient::new();
    with_queue_url_map(&client);
    with_receive_series(
        &client,
        10,
        vec![
            receive_result(vec![test_message("1")]),
            receive_result(vec![]),
        ],
    );
    client.on("receiveMessage", Expect::exactly(2));

    let connection = connection(
        vec![
            ("queue_name", s("queue")),
            ("account", Value::Int(123)),
            ("auto_setup", Value::Bool(false)),
            ("buffer_size", Value::Int(9)),
        ],
        client.client(),
        None,
    );
    assert!(connection.get(12).unwrap().is_some());
    assert!(connection.get(12).unwrap().is_none());
}

/// A message with the `X-Symfony-Messenger` attribute `messenger` and the
/// attribute `baz` = `qux`.
fn headers_message(id: &str, handle: &str, messenger: &str) -> Message {
    let attribute = |value: &str| MessageAttributeValue {
        data_type: "String".to_owned(),
        string_value: Some(value.to_owned()),
        ..MessageAttributeValue::default()
    };
    Message {
        message_id: Some(id.to_owned()),
        receipt_handle: Some(handle.to_owned()),
        body: Some("foo".to_owned()),
        message_attributes: Some(vec![
            ("X-Symfony-Messenger".to_owned(), attribute(messenger)),
            ("baz".to_owned(), attribute("qux")),
        ]),
        ..Message::default()
    }
}

#[test]
fn testGetIgnoresMessengerHeadersThatAreNotAJsonObject() {
    let client = MockSqsClient::new()
        .on("receiveMessage", Expect::exactly(3))
        .consecutive(
            "receiveMessage",
            vec![
                Ok(receive_result(vec![headers_message("1", "a", "\"bar\"")])),
                Ok(receive_result(vec![headers_message("2", "b", "123")])),
                Ok(receive_result(vec![headers_message(
                    "3",
                    "c",
                    "{\"type\":\"bar\"}",
                )])),
            ],
        );

    let connection = connection(
        vec![("auto_setup", Value::Bool(false))],
        client.client(),
        Some(MY_QUEUE),
    );

    let headers = |connection: &Connection| connection.get(1).unwrap().unwrap()[0].headers.clone();
    assert_eq!(map(vec![("baz", s("qux"))]), headers(&connection));
    assert_eq!(map(vec![("baz", s("qux"))]), headers(&connection));
    assert_eq!(
        map(vec![("type", s("bar")), ("baz", s("qux"))]),
        headers(&connection)
    );
}

#[test]
fn testUnexpectedSqsError() {
    let client = MockSqsClient::new().on(
        "getQueueUrl",
        Expect::once().with(vec![map_value(vec![
            ("QueueName", s("queue")),
            ("QueueOwnerAWSAccountId", Value::Int(123)),
        ])]),
    );
    client.answer("getQueueUrl", |_| {
        ResultMockFactory::create_failing::<GetQueueUrlResult>(400, Some("SQS error happens"), &[])
    });

    let connection = connection(
        vec![
            ("queue_name", s("queue")),
            ("account", Value::Int(123)),
            ("auto_setup", Value::Bool(false)),
        ],
        client.client(),
        None,
    );
    let e = connection.get(1).unwrap_err();
    assert!(e.is_a(HTTP_EXCEPTION), "{}", e.class());
    assert!(
        e.message().to_string_lossy().contains("SQS error happens"),
        "{:?}",
        e.message()
    );
}

#[test]
fn testGetKeepsBufferedMessagesWhenTheReceiveFails() {
    let queue_url = "https://sqs.eu-west-1.amazonaws.com/123456789012/queue";
    let handle_message = |id: &str, handle: &str| Message {
        receipt_handle: Some(handle.to_owned()),
        ..test_message(id)
    };
    let client = MockSqsClient::new()
        .on("receiveMessage", Expect::exactly(2))
        .consecutive(
            "receiveMessage",
            vec![
                Ok(receive_result(vec![
                    handle_message("1", "handle-1"),
                    handle_message("2", "handle-2"),
                ])),
                ResultMockFactory::create_failing::<ReceiveMessageResult>(
                    500,
                    Some("SQS is unavailable"),
                    &[],
                ),
            ],
        )
        .on(
            "changeMessageVisibility",
            Expect::once().with(vec![map_value(vec![
                ("QueueUrl", s(queue_url)),
                ("ReceiptHandle", s("handle-2")),
                ("VisibilityTimeout", Value::Int(0)),
            ])]),
        );

    let connection = connection(
        vec![
            ("queue_name", s("queue")),
            ("auto_setup", Value::Bool(false)),
        ],
        client.client(),
        Some(queue_url),
    );

    assert_eq!("handle-1", connection.get(1).unwrap().unwrap()[0].id);

    let e = connection
        .get(2)
        .expect_err("The receive should have failed.");
    assert!(e.is_a(HTTP_EXCEPTION), "{}", e.class());

    connection.reset().unwrap();
}

/// The `createPollingClientThatCannotResume()` client: its first
/// `stream()` times out with the response pending; any later one throws,
/// as an HTTP client decorator does when the response was consumed.
struct PollingClientThatCannotResume {
    response: Mutex<Option<Response>>,
    stream_calls: AtomicUsize,
}

impl PollingClientThatCannotResume {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            response: Mutex::new(None),
            stream_calls: AtomicUsize::new(0),
        })
    }

    fn response(&self) -> Response {
        lock(&self.response).clone().expect("a request")
    }
}

impl HttpClientInterface for PollingClientThatCannotResume {
    fn request(&self, _method: &str, _url: &[u8], _options: PhpArray) -> HttpResult<Response> {
        let response: Response = MockResponse::new("", PhpArray::new());
        *lock(&self.response) = Some(Arc::clone(&response));
        Ok(response)
    }

    fn stream(&self, _responses: Vec<Response>, _timeout: Option<f64>) -> ResponseStream {
        if self.stream_calls.fetch_add(1, Ordering::SeqCst) + 1 > 1 {
            return Box::new(std::iter::once(Err(HttpClientException::other(
                "LogicException",
                "Instance of \"Symfony\\Component\\HttpClient\\Response\\CurlResponse\" is already consumed and cannot be managed by \"Symfony\\Component\\HttpClient\\Response\\AsyncResponse\". A decorated client should not call any of the response's methods in its \"request()\" method.",
            ))));
        }

        let response = self.response();
        let timeout_chunk: Chunk = Arc::new(ErrorChunk::timeout(0, "Idle timeout reached"));

        Box::new(std::iter::once(Ok((response, timeout_chunk))))
    }

    fn with_options(&self, _options: PhpArray) -> HttpResult<Self> {
        Ok(Self {
            response: Mutex::new(None),
            stream_calls: AtomicUsize::new(0),
        })
    }
}

/// `new SqsClient(['region' => 'eu-west-1', 'accessKeyId' => 'key',
/// 'accessKeySecret' => 'secret'], null, $httpClient)`.
fn keyed_client(http_client: &SharedHttpClient) -> Arc<dyn SqsApi> {
    Arc::new(sqs_client(
        vec![
            ("region", s("eu-west-1")),
            ("accessKeyId", s("key")),
            ("accessKeySecret", s("secret")),
        ],
        http_client,
    ))
}

/// The connection of the queue `queue` over `client`.
fn queue_connection(client: Arc<dyn SqsApi>) -> Connection {
    connection(
        vec![
            ("queue_name", s("queue")),
            ("auto_setup", Value::Bool(false)),
        ],
        client,
        Some("https://sqs.eu-west-1.amazonaws.com/123456789012/queue"),
    )
}

fn is_canceled(response: &Response) -> bool {
    response.get_info(Some("canceled")).is_truthy()
}

#[test]
fn testDestructDoesNotThrowWhenTheInFlightReceiveCannotBeResumed() {
    let http_client = PollingClientThatCannotResume::new();
    let connection = queue_connection(keyed_client(
        &(Arc::clone(&http_client) as SharedHttpClient),
    ));

    assert!(connection.get(1).unwrap().is_none());

    drop(connection);

    assert!(is_canceled(&http_client.response()));
}

#[test]
fn testResetDiscardsTheInFlightReceiveThatCannotBeResumed() {
    let http_client = PollingClientThatCannotResume::new();
    let connection = queue_connection(keyed_client(
        &(Arc::clone(&http_client) as SharedHttpClient),
    ));

    assert!(connection.get(1).unwrap().is_none());

    connection.reset().unwrap();

    assert!(is_canceled(&http_client.response()));
}

/// `new MockResponse('', ['error' => 'Connection timed out'])`.
fn timed_out() -> Arc<MockResponse> {
    MockResponse::new("", map(vec![("error", s("Connection timed out"))]))
}

#[test]
fn testDestructDoesNotThrowOnNetworkFailure() {
    let http_client: SharedHttpClient = Arc::new(MockHttpClient::new(
        ResponseFactory::response(timed_out()),
        None,
    ));
    let connection = queue_connection(keyed_client(&http_client));

    let e = connection
        .get(1)
        .expect_err("The receive should have failed.");
    assert!(e.is_a(NETWORK_EXCEPTION), "{}", e.class());

    drop(connection);
}

#[test]
fn testResetDiscardsTheFailedResponseOnNetworkFailure() {
    let http_client: SharedHttpClient = Arc::new(MockHttpClient::new(
        ResponseFactory::response(timed_out()),
        None,
    ));
    let connection = queue_connection(keyed_client(&http_client));

    let e = connection
        .get(1)
        .expect_err("The receive should have failed.");
    assert!(e.is_a(NETWORK_EXCEPTION), "{}", e.class());

    connection.reset().unwrap();
}

/// `getMockedQueueUrlResponse()` (async-aws/sqs 2).
fn get_mocked_queue_url_response() -> Arc<MockResponse> {
    MockResponse::new(
        "{\n    \"QueueUrl\": \"https://sqs.us-east-2.amazonaws.com/123456789012/MyQueue\"\n}",
        PhpArray::new(),
    )
}

/// `getMockedReceiveMessageResponse()` (async-aws/sqs 2).
fn get_mocked_receive_message_response() -> Arc<MockResponse> {
    MockResponse::new(
        r#"{
    "Messages": [
        {
            "Attributes": {
                "SenderId": "195004372649",
                "ApproximateFirstReceiveTimestamp": "1250700979248",
                "ApproximateReceiveCount": "5",
                "SentTimestamp": "1238099229000"
            },
            "Body": "This is a test message",
            "MD5OfBody": "fafb00f5732ab283681e124bf8747ed1",
            "MessageId": "5fea7756-0ea4-451a-a703-a558b933e274",
            "ReceiptHandle": "MbZj6wDWli+JvwwJaBV+3dcjk2YW2vA3+STFFljTM8tJJg6HRG6PYSasuWXPJB+CwLj1FjgXUv1uSj1gUPAWV66FU/WeR4mq2OKpEGYWbnLmpRCJVAyeMjeU5ZBdtcQ+QEauMZc8ZRv37sIW2iJKq3M9MFx1YvV11A2x/KSbkJ0="
        }
    ]
}"#,
        PhpArray::new(),
    )
}

#[test]
fn testGetSendsANewRequestAfterANetworkFailure() {
    let mock = Arc::new(MockHttpClient::new(
        ResponseFactory::sequence([
            timed_out().into(),
            get_mocked_receive_message_response().into(),
        ]),
        None,
    ));
    let connection = queue_connection(keyed_client(&(Arc::clone(&mock) as SharedHttpClient)));

    let e = connection
        .get(1)
        .expect_err("The receive should have failed.");
    assert!(e.is_a(NETWORK_EXCEPTION), "{}", e.class());

    assert!(connection.get(1).unwrap().is_some());
    assert_eq!(2, mock.get_requests_count());
}

/// The HTTP client of `createClientThatNeverAnswersTheFirstRequest()`.
struct ClientThatNeverAnswersTheFirstRequest {
    client: MockHttpClient,
    responses: Mutex<Vec<Response>>,
    answer_first_request: AtomicBool,
}

impl ClientThatNeverAnswersTheFirstRequest {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            client: MockHttpClient::new(
                ResponseFactory::callback(|_, _, _| {
                    Ok(get_mocked_receive_message_response().into())
                }),
                None,
            ),
            responses: Mutex::new(Vec::new()),
            answer_first_request: AtomicBool::new(false),
        })
    }

    /// `$httpClient->responses`.
    fn responses(&self) -> Vec<Response> {
        lock(&self.responses).clone()
    }
}

impl HttpClientInterface for ClientThatNeverAnswersTheFirstRequest {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> HttpResult<Response> {
        let response = self.client.request(method, url, options)?;
        lock(&self.responses).push(Arc::clone(&response));
        Ok(response)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        if !Arc::ptr_eq(&responses[0], &self.responses()[0])
            || self.answer_first_request.load(Ordering::SeqCst)
        {
            return self.client.stream(responses, timeout);
        }

        let chunk: Chunk = Arc::new(ErrorChunk::timeout(0, "Idle timeout reached"));
        Box::new(
            responses
                .into_iter()
                .map(move |response| Ok((response, Arc::clone(&chunk)))),
        )
    }

    fn with_options(&self, _options: PhpArray) -> HttpResult<Self> {
        Err(HttpClientException::other(
            "LogicException",
            "The tests do not call withOptions().",
        ))
    }
}

/// The connection of the two tests below.
fn long_poll_connection(http_client: &Arc<ClientThatNeverAnswersTheFirstRequest>) -> Connection {
    connection(
        vec![
            ("queue_name", s("queue")),
            ("auto_setup", Value::Bool(false)),
            ("wait_time", Value::Int(20)),
        ],
        keyed_client(&(Arc::clone(http_client) as SharedHttpClient)),
        Some("https://sqs.eu-west-1.amazonaws.com/123456789012/queue"),
    )
}

#[test]
fn testGetSendsANewRequestWhenTheLongPollIsNeverAnswered() {
    let _clock = clock::mock(1_766_000_000);
    let http_client = ClientThatNeverAnswersTheFirstRequest::new();
    let connection = long_poll_connection(&http_client);

    assert!(connection.get(1).unwrap().is_none());

    clock::sleep(25);
    assert!(connection.get(1).unwrap().is_none());
    assert_eq!(1, http_client.responses().len());
    assert!(!is_canceled(&http_client.responses()[0]));

    clock::sleep(10);
    assert!(connection.get(1).unwrap().is_none());
    assert_eq!(1, http_client.responses().len());
    assert!(is_canceled(&http_client.responses()[0]));

    assert!(connection.get(1).unwrap().is_some());
    assert_eq!(2, http_client.responses().len());
}

#[test]
fn testGetReadsALongPollAnsweredWhileTheWorkerWasBusy() {
    let _clock = clock::mock(1_766_000_000);
    let http_client = ClientThatNeverAnswersTheFirstRequest::new();
    let connection = long_poll_connection(&http_client);

    assert!(connection.get(1).unwrap().is_none());

    clock::sleep(3600);
    http_client
        .answer_first_request
        .store(true, Ordering::SeqCst);

    assert!(connection.get(1).unwrap().is_some());
    assert_eq!(1, http_client.responses().len());
}

#[rstest]
#[case::queue_url(
    "https://sqs.us-east-2.amazonaws.com/123456/queue",
    "https://sqs.us-east-2.amazonaws.com/123456/queue"
)]
#[case::queue_url_with_credentials(
    "https://KEY:SECRET@sqs.us-east-2.amazonaws.com/123456/queue",
    "https://sqs.us-east-2.amazonaws.com/123456/queue"
)]
#[case::queue_url_with_query(
    "https://sqs.us-east-2.amazonaws.com/123456/queue?auto_setup=1",
    "https://sqs.us-east-2.amazonaws.com/123456/queue"
)]
#[case::eusc_partition(
    "https://sqs.eusc-de-east-1.amazonaws.eu/123456/queue",
    "https://sqs.eusc-de-east-1.amazonaws.eu/123456/queue"
)]
#[case::china_partition(
    "https://sqs.cn-north-1.amazonaws.com.cn/123456/queue",
    "https://sqs.cn-north-1.amazonaws.com.cn/123456/queue"
)]
fn testInjectQueueUrl(#[case] dsn: &str, #[case] queue_url: &str) {
    let connection = Connection::from_dsn(dsn, &PhpArray::new(), None, None).unwrap();

    assert_eq!(Some(queue_url.to_owned()), connection.queue_url());
}

#[rstest]
#[case::no_account("https://sqs.us-east-2.amazonaws.com/queue")]
#[case::not_an_aws_host("https://us-east-2/123456/ab1-MyQueue-A2BCDEF3GHI4")]
#[case::sqs_scheme("sqs://default/queue")]
#[case::evil_domain("https://sqs.us-east-2.amazonaws.evil.com/123456/queue")]
#[case::co_uk_domain("https://sqs.us-east-2.amazonaws.co.uk/123456/queue")]
fn testNotInjectQueueUrl(#[case] dsn: &str) {
    let connection = Connection::from_dsn(dsn, &PhpArray::new(), None, None).unwrap();

    assert_eq!(None, connection.queue_url());
}

#[test]
fn testGetQueueUrlNotCalled() {
    let client = MockSqsClient::new()
        .on("getQueueUrl", Expect::never())
        .on("deleteMessage", Expect::once());
    let connection = connection(
        vec![
            ("queue_name", s("ab1-MyQueue-A2BCDEF3GHI4")),
            ("account", s("123456789012")),
        ],
        client.client(),
        Some("https://sqs.us-east-2.amazonaws.com/123456789012/ab1-MyQueue-A2BCDEF3GHI4"),
    );

    connection.delete("id").unwrap();
}

/// A `NullLogger` mock that counts its `debug()` calls.
#[derive(Default)]
struct DebugCounter {
    debug: AtomicUsize,
}

impl LoggerInterface for DebugCounter {
    fn log(&self, level: LogLevel, _message: &str, _context: Context) {
        if level == LogLevel::Debug {
            self.debug.fetch_add(1, Ordering::SeqCst);
        }
    }
}

fn logger_connection(dsn: &str) -> (Connection, Arc<DebugCounter>) {
    let client: SharedHttpClient = Arc::new(MockHttpClient::new(
        ResponseFactory::sequence([
            get_mocked_queue_url_response().into(),
            get_mocked_receive_message_response().into(),
        ]),
        None,
    ));
    let logger = Arc::new(DebugCounter::default());
    let connection = Connection::from_dsn(
        dsn,
        &map(vec![
            ("access_key", s("foo")),
            ("secret_key", s("bar")),
            ("auto_setup", Value::Bool(false)),
        ]),
        Some(client),
        Some(Arc::clone(&logger) as SharedLogger),
    )
    .unwrap();
    (connection, logger)
}

#[test]
fn testLoggerWithoutDebugOption() {
    let (connection, logger) = logger_connection("sqs://default");
    connection.get(1).unwrap();
    assert_eq!(0, logger.debug.load(Ordering::SeqCst));
}

#[test]
fn testLoggerWithDebugOption() {
    let (connection, logger) = logger_connection("sqs://default?debug=true");
    connection.get(1).unwrap();
    assert_eq!(4, logger.debug.load(Ordering::SeqCst));
}

fn change_visibility_expect(queue_url: &str, id: &str, visibility_timeout: i64) -> Expect {
    Expect::once().with(vec![map_value(vec![
        ("QueueUrl", s(queue_url)),
        ("ReceiptHandle", s(id)),
        ("VisibilityTimeout", Value::Int(visibility_timeout)),
    ])])
}

#[test]
fn testKeepalive() {
    let visibility_timeout = 30;
    let client = MockSqsClient::new().on(
        "changeMessageVisibility",
        change_visibility_expect(MY_QUEUE, "abc", visibility_timeout),
    );

    let connection = connection(
        vec![("visibility_timeout", Value::Int(visibility_timeout))],
        client.client(),
        Some(MY_QUEUE),
    );
    connection.keepalive("abc", None).unwrap();
}

#[test]
fn testKeepaliveWithoutVisibilityTimeout() {
    let client = MockSqsClient::new().on(
        "changeMessageVisibility",
        change_visibility_expect(MY_QUEUE, "abc", 5),
    );

    let connection = connection(vec![], client.client(), Some(MY_QUEUE));
    connection.keepalive("abc", Some(5)).unwrap();
}

#[test]
fn testKeepaliveWithoutVisibilityTimeoutNorInterval() {
    let client = MockSqsClient::new().never_anything();

    let connection = connection(vec![], client.client(), Some(MY_QUEUE));

    let e = connection.keepalive("abc", None).unwrap_err();
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert_eq!(
        PhpString::from(
            "Cannot keep an Amazon SQS message alive without a \"visibility_timeout\" option on the transport."
        ),
        e.message()
    );
}

#[test]
fn testDeleteOnReject() {
    let client = MockSqsClient::new().on(
        "deleteMessage",
        Expect::once().with(vec![map_value(vec![
            ("QueueUrl", s(MY_QUEUE)),
            ("ReceiptHandle", s("abc")),
        ])]),
    );

    let connection = connection(vec![], client.client(), Some(MY_QUEUE));
    connection.reject("abc").unwrap();
}

#[test]
fn testDoNotDeleteOnRejection() {
    let client = MockSqsClient::new().on(
        "changeMessageVisibility",
        change_visibility_expect(MY_QUEUE, "abc", 0),
    );

    let connection = connection(
        vec![
            ("delete_on_rejection", Value::Bool(false)),
            ("visibility_timeout", Value::Int(30)),
        ],
        client.client(),
        Some(MY_QUEUE),
    );
    connection.reject("abc").unwrap();
}

#[test]
fn testDoNotDeleteOnRejectionWithRetryDelay() {
    let retry_delay = 5;
    let client = MockSqsClient::new().on(
        "changeMessageVisibility",
        change_visibility_expect(MY_QUEUE, "abc", retry_delay),
    );

    let connection = connection(
        vec![
            ("delete_on_rejection", Value::Bool(false)),
            ("retry_delay", Value::Int(retry_delay)),
        ],
        client.client(),
        Some(MY_QUEUE),
    );
    connection.reject("abc").unwrap();
}

#[test]
fn testKeepaliveWithTooSmallTtl() {
    let client = MockSqsClient::new().never_anything();

    let connection = connection(
        vec![("visibility_timeout", Value::Int(1))],
        client.client(),
        Some(MY_QUEUE),
    );

    let e = connection.keepalive("123", Some(2)).unwrap_err();
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert_eq!(
        PhpString::from(
            "SQS visibility_timeout (1s) cannot be smaller than the keepalive interval (2s)."
        ),
        e.message()
    );
}

fn queue_attributes() -> Vec<(&'static str, Value)> {
    vec![
        (queue_attribute_name::MESSAGE_RETENTION_PERIOD, s("900")),
        (queue_attribute_name::MAXIMUM_MESSAGE_SIZE, s("1024")),
    ]
}

fn queue_tags() -> Vec<(&'static str, Value)> {
    vec![("tag1", s("value1")), ("tag2", s("value2"))]
}

#[test]
fn testQueueAttributesAndTags() {
    let queue_name = "queueName.fifo";
    let mut attributes = queue_attributes();
    attributes.push((queue_attribute_name::FIFO_QUEUE, s("true")));

    let client = MockSqsClient::new()
        .on(
            "createQueue",
            Expect::once().with(vec![map_value(vec![
                ("QueueName", s(queue_name)),
                ("Attributes", map_value(attributes)),
                ("tags", map_value(queue_tags())),
            ])]),
        )
        .answer("queueExists", |_| {
            ResultMockFactory::waiter::<QueueExistsWaiter>(WaiterState::Failure)
        });

    let connection = connection(
        vec![
            ("queue_name", s(queue_name)),
            ("queue_attributes", map_value(queue_attributes())),
            ("queue_tags", map_value(queue_tags())),
        ],
        client.client(),
        None,
    );

    let e = connection.setup().unwrap_err();
    assert!(e.is_a(TRANSPORT_EXCEPTION), "{}", e.class());
}

#[test]
fn testQueueAttributesAndTagsFromDsn() {
    let http_client = mock_http_client();

    let queue_name = "queueName";

    assert_eq!(
        expected(
            vec![
                ("queue_name", s(queue_name)),
                ("queue_attributes", map_value(queue_attributes())),
                ("queue_tags", map_value(queue_tags())),
            ],
            anonymous("eu-west-1"),
            &http_client,
            None,
        ),
        from_dsn(
            &format!("sqs://default/{queue_name}"),
            vec![
                ("queue_attributes", map_value(queue_attributes())),
                ("queue_tags", map_value(queue_tags())),
            ],
            &http_client,
        )
    );
}

#[test]
fn testGetReturnsSystemAttributes() {
    let message = Message {
        attributes: Some(vec![
            (
                message_system_attribute_name::APPROXIMATE_RECEIVE_COUNT.to_owned(),
                "3".to_owned(),
            ),
            (
                message_system_attribute_name::SENT_TIMESTAMP.to_owned(),
                "1638000000000".to_owned(),
            ),
        ]),
        ..test_message("1")
    };
    let client = MockSqsClient::new().on("receiveMessage", Expect::once());
    with_queue_url_map(&client);
    with_receive_series(&client, 9, vec![receive_result(vec![message])]);

    let connection = connection(
        vec![
            ("queue_name", s("queue")),
            ("account", Value::Int(123)),
            ("auto_setup", Value::Bool(false)),
        ],
        client.client(),
        None,
    );

    let message = connection.get(1).unwrap().unwrap();
    assert_eq!(
        map(vec![
            ("ApproximateReceiveCount", s("3")),
            ("SentTimestamp", s("1638000000000")),
        ]),
        message[0].system_attributes
    );
}

/// A client without the queue, whose `createQueue()` is called `create`.
fn client_without_queue(create: Expect) -> Arc<MockSqsClient> {
    MockSqsClient::new()
        .answer("queueExists", |_| {
            Ok(ResultMockFactory::waiter::<QueueExistsWaiter>(WaiterState::Failure).unwrap())
        })
        .on("createQueue", create)
}

#[test]
fn testSetupDoesNotAskStsWhenNoAccountIsConfigured() {
    let client = client_without_queue(Expect::once());
    let connection = connection(vec![("queue_name", s("queue"))], client.client(), None)
        .with_sts_client(MockStsClient::with_account(None));

    let e = connection.setup().unwrap_err();
    assert!(e.is_a(TRANSPORT_EXCEPTION), "{}", e.class());
}

#[test]
fn testSetupCreatesTheQueueWhenTheConfiguredAccountIsTheCallerOne() {
    let client = client_without_queue(Expect::once());
    let connection = connection(
        vec![("queue_name", s("queue")), ("account", s("123"))],
        client.client(),
        None,
    )
    .with_sts_client(MockStsClient::with_account(Some("123")));

    let e = connection.setup().unwrap_err();
    assert!(e.is_a(TRANSPORT_EXCEPTION), "{}", e.class());
}

#[test]
fn testSetupThrowsWhenTheConfiguredAccountIsAnotherOne() {
    let client = client_without_queue(Expect::never());
    let connection = connection(
        vec![("queue_name", s("queue")), ("account", s("123"))],
        client.client(),
        None,
    )
    .with_sts_client(MockStsClient::with_account(Some("999")));

    let e = connection.setup().unwrap_err();
    assert!(e.is_a(INVALID_ARGUMENT), "{}", e.class());
    assert!(
        e.message()
            .to_string_lossy()
            .contains("can't be created when another account is provided")
    );
}

/// The arguments of the calls of a client method, in order.
type Requests = Arc<Mutex<Vec<PhpArray>>>;

/// A client of `queue_url` that keeps the arguments of `method`, whose
/// results are made by `answer`.
fn recording_client<T: 'static>(
    queue_url: &'static str,
    method: &'static str,
    calls: usize,
    mut answer: impl FnMut() -> AwsResult<T> + Send + 'static,
) -> (Arc<MockSqsClient>, Requests) {
    let requests = Requests::default();
    let recorded = Arc::clone(&requests);
    let client = MockSqsClient::new()
        .answer("getQueueUrl", |_| Ok(queue_url_result(queue_url)))
        .on(method, Expect::exactly(calls))
        .answer(method, move |args| {
            lock(&recorded).push(args.clone());
            answer()
        });
    (client, requests)
}

fn batch_result(failed: Vec<BatchResultErrorEntry>) -> SendMessageBatchResult {
    ResultMockFactory::create::<SendMessageBatchResult>(SendMessageBatchData {
        successful: Vec::new(),
        failed,
    })
}

fn named_queue_connection(queue_name: &str, client: &Arc<MockSqsClient>) -> Connection {
    connection(
        vec![
            ("queue_name", s(queue_name)),
            ("auto_setup", Value::Bool(false)),
        ],
        client.client(),
        None,
    )
}

fn message(body: impl Into<PhpString>) -> SqsMessage {
    SqsMessage {
        body: body.into(),
        ..SqsMessage::default()
    }
}

/// `array_column($entries, $name)` of a request's `Entries`.
fn column(request: &PhpArray, name: &str) -> Vec<Value> {
    request
        .get(&"Entries".into())
        .and_then(Value::as_array)
        .unwrap()
        .values()
        .filter_map(|entry| entry.as_array().unwrap().get(&name.into()).cloned())
        .collect()
}

fn assert_unique_id(id: &Value) {
    let id = id.to_php_string().unwrap().to_string_lossy().into_owned();
    assert!(
        id.len() == 32
            && id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "{id}"
    );
}

const MY_FIFO_QUEUE: &str = "https://sqs.us-east-2.amazonaws.com/123456789012/MyQueue.fifo";

#[test]
fn testSendOnFifoQueueUsesAUniqueDeduplicationIdByDefault() {
    let (client, sent) = recording_client(MY_FIFO_QUEUE, "sendMessage", 3, || {
        Ok(ResultMockFactory::create::<SendMessageResult>(
            SendMessageData::default(),
        ))
    });
    let connection = named_queue_connection("queue.fifo", &client);
    let foo = SqsMessage {
        headers: map(vec![("type", s("foo"))]),
        ..message("body")
    };

    // the same message dispatched twice must not be deduplicated by the queue
    connection.send(&foo).unwrap();
    connection.send(&foo).unwrap();
    connection
        .send(&SqsMessage {
            message_deduplication_id: Some("explicit-id".to_owned()),
            ..foo
        })
        .unwrap();

    let sent = lock(&sent);
    let field = |i: usize, name: &str| sent[i].get(&name.into()).cloned().unwrap();
    assert_unique_id(&field(0, "MessageDeduplicationId"));
    assert_unique_id(&field(1, "MessageDeduplicationId"));
    assert_ne!(
        field(0, "MessageDeduplicationId"),
        field(1, "MessageDeduplicationId")
    );
    assert_eq!(s("explicit-id"), field(2, "MessageDeduplicationId"));
    for i in 0..3 {
        assert_eq!(
            s(&format!("{}::send", Connection::CLASS)),
            field(i, "MessageGroupId")
        );
    }
}

#[test]
fn testSendBatchSendsUpToTenMessagesPerRequest() {
    let (client, requests) = recording_client(MY_QUEUE, "sendMessageBatch", 2, || {
        Ok(batch_result(Vec::new()))
    });

    let messages: Vec<(Key, SqsMessage)> = (0..12)
        .map(|i| {
            (
                Key::from(format!("m{i}")),
                SqsMessage {
                    headers: map(vec![("type", s("foo"))]),
                    delay: (i == 0).then_some(10),
                    ..message(format!("body {i}"))
                },
            )
        })
        .collect();

    let connection = named_queue_connection("queue", &client);

    assert!(connection.send_batch(&messages).unwrap().is_empty());
    let requests = lock(&requests);
    assert_eq!(Some(&s(MY_QUEUE)), requests[0].get(&"QueueUrl".into()));
    let ids = |count: i64| -> Vec<Value> { (0..count).map(|id| s(&id.to_string())).collect() };
    assert_eq!(ids(10), column(&requests[0], "Id"));
    assert_eq!(ids(2), column(&requests[1], "Id"));
    assert_eq!(
        vec![s("body 10"), s("body 11")],
        column(&requests[1], "MessageBody")
    );
    // only the first entry has a delay
    assert_eq!(vec![Value::Int(10)], column(&requests[0], "DelaySeconds"));
    assert_eq!(
        map_value(vec![(
            "type",
            map_value(vec![("DataType", s("String")), ("StringValue", s("foo"))])
        )]),
        column(&requests[0], "MessageAttributes")[0]
    );
}

#[test]
fn testSendBatchSplitsTheMessagesThatExceedThePayloadLimit() {
    let (client, requests) = recording_client(MY_QUEUE, "sendMessageBatch", 3, || {
        Ok(batch_result(Vec::new()))
    });
    let connection = named_queue_connection("queue", &client);

    let [a, b, c, d] = [
        "a".repeat(100_000),
        "b".repeat(100_000),
        "c".repeat(100_000),
        "d".repeat(300_000),
    ];
    let messages: Vec<(Key, SqsMessage)> = [&a, &b, &c, &d]
        .into_iter()
        .zip(0..)
        .map(|(body, key)| (Key::Int(key), message(body.as_str())))
        .collect();

    assert!(connection.send_batch(&messages).unwrap().is_empty());
    let bodies: Vec<Vec<Value>> = lock(&requests)
        .iter()
        .map(|request| column(request, "MessageBody"))
        .collect();
    assert_eq!(vec![vec![s(&a), s(&b)], vec![s(&c)], vec![s(&d)]], bodies);
}

#[test]
fn testSendBatchReportsTheMessagesSqsRefused() {
    let (client, _requests) = recording_client(MY_QUEUE, "sendMessageBatch", 1, || {
        Ok(batch_result(vec![BatchResultErrorEntry {
            id: "1".to_owned(),
            sender_fault: true,
            code: "InvalidParameterValue".to_owned(),
            message: Some("Invalid body.".to_owned()),
        }]))
    });
    let connection = named_queue_connection("queue", &client);
    let exceptions = connection
        .send_batch(&[
            (Key::from("a"), message("body a")),
            (Key::from("b"), message("body b")),
            (Key::from("c"), message("body c")),
        ])
        .unwrap();

    let [(key, e)] = exceptions.as_slice() else {
        panic!("one message was refused");
    };
    assert_eq!(&Key::from("b"), key);
    assert!(e.is_a(TRANSPORT_EXCEPTION), "{}", e.class());
    assert_eq!(
        PhpString::from("InvalidParameterValue: Invalid body."),
        e.message()
    );
}

#[test]
fn testSendBatchStopsAtTheFirstFailedRequest() {
    let mut calls = 0;
    let (client, _requests) = recording_client(MY_QUEUE, "sendMessageBatch", 2, move || {
        calls += 1;
        if calls == 1 {
            Ok(batch_result(Vec::new()))
        } else {
            ResultMockFactory::create_failing::<SendMessageBatchResult>(400, None, &[])
        }
    });
    let messages: Vec<(Key, SqsMessage)> = (0..25)
        .map(|i| (Key::Int(i), message(format!("body {i}"))))
        .collect();

    let connection = named_queue_connection("queue", &client);
    let exceptions = connection.send_batch(&messages).unwrap();

    let keys: Vec<Key> = exceptions.iter().map(|(key, _)| key.clone()).collect();
    assert_eq!((10..25).map(Key::Int).collect::<Vec<_>>(), keys);
    let e = &exceptions[0].1;
    assert!(e.is_a(TRANSPORT_EXCEPTION), "{}", e.class());
    assert!(e.previous().is_some_and(|e| e.is_a(HTTP_EXCEPTION)));
    assert!(Arc::ptr_eq(e, &exceptions[14].1));
}

#[test]
fn testSendBatchOnFifoQueue() {
    let (client, requests) = recording_client(MY_FIFO_QUEUE, "sendMessageBatch", 1, || {
        Ok(batch_result(Vec::new()))
    });
    let connection = named_queue_connection("queue.fifo", &client);
    connection
        .send_batch(&[
            (
                Key::Int(0),
                SqsMessage {
                    delay: Some(10),
                    ..message("body")
                },
            ),
            (Key::Int(1), message("body")),
            (
                Key::Int(2),
                SqsMessage {
                    message_group_id: Some("group".to_owned()),
                    message_deduplication_id: Some("explicit-id".to_owned()),
                    ..message("body")
                },
            ),
        ])
        .unwrap();

    let requests = lock(&requests);
    let default_group = s(&format!("{}::send", Connection::CLASS));
    assert_eq!(
        vec![default_group.clone(), default_group, s("group")],
        column(&requests[0], "MessageGroupId")
    );
    let ids = column(&requests[0], "MessageDeduplicationId");
    assert_unique_id(&ids[0]);
    assert_ne!(ids[0], ids[1]);
    assert_eq!(s("explicit-id"), ids[2]);
    assert_eq!(0, column(&requests[0], "DelaySeconds").len());
}

/// `new Connection(['auto_setup' => false] + $configuration, $client,
/// 'https://sqs.us-east-2.amazonaws.com/123456789012/MyQueue')`.
fn my_queue_connection(
    client: &Arc<MockSqsClient>,
    configuration: Vec<(&str, Value)>,
) -> Connection {
    let mut configuration = configuration;
    configuration.push(("auto_setup", Value::Bool(false)));
    connection(configuration, client.client(), Some(MY_QUEUE))
}

/// The `MessageAttributes` of `$connection->send('foo', $headers)`.
fn sent_attributes(headers: Vec<(&str, Value)>) -> Vec<(String, MessageAttributeValue)> {
    let client = MockSqsClient::new().on("sendMessage", Expect::once());
    my_queue_connection(&client, vec![])
        .send(&SqsMessage {
            headers: map(headers),
            ..message("foo")
        })
        .unwrap();
    std::mem::take(&mut *lock(&client.sent_attributes))
}

/// `$attributes[$name]->getStringValue()`.
fn attribute<'a>(attributes: &'a [(String, MessageAttributeValue)], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|(key, _)| key == name)
        .and_then(|(_, attribute)| attribute.get_string_value())
}

/// `json_decode($attributes['X-Symfony-Messenger']->getStringValue(), true)`.
fn packed_headers(attributes: &[(String, MessageAttributeValue)]) -> Value {
    json::decode_assoc(
        attribute(attributes, "X-Symfony-Messenger")
            .unwrap()
            .as_bytes(),
        512,
        false,
    )
    .unwrap()
}

#[test]
fn testSendPacksReservedAttributeNamesRegardlessOfCase() {
    let attributes = sent_attributes(vec![
        ("aws.trace", s("a")),
        ("AmAzOn.event", s("b")),
        ("awsx.trace", s("c")),
    ]);

    assert_eq!(
        map_value(vec![("aws.trace", s("a")), ("AmAzOn.event", s("b"))]),
        packed_headers(&attributes)
    );
    assert_eq!(Some("c"), attribute(&attributes, "awsx.trace"));
    assert_eq!(2, attributes.len());
}

#[test]
fn testSendPreservesEmptyHeadersWithoutCreatingEmptyAttributes() {
    let attributes = sent_attributes(vec![("optional", s("")), ("count", s("0"))]);

    assert_eq!(None, attribute(&attributes, "optional"));
    assert_eq!(
        map_value(vec![("optional", s(""))]),
        packed_headers(&attributes)
    );
    assert_eq!(Some("0"), attribute(&attributes, "count"));
}

#[test]
fn testInvalidPackedHeaderStopsTheSend() {
    let client = MockSqsClient::new().on("sendMessage", Expect::never());

    let e = my_queue_connection(&client, vec![])
        .send(&SqsMessage {
            headers: map(vec![
                ("trace:id", Value::String(PhpString::from(b"\xFF".to_vec()))),
                ("message:type", s("order")),
            ]),
            ..message("foo")
        })
        .unwrap_err();

    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\TransportException"));
    assert_eq!(
        PhpString::from("Malformed UTF-8 characters, possibly incorrectly encoded"),
        e.message()
    );
}

#[test]
fn testSendPacksExcessHeadersIntoTheMessengerAttribute() {
    let names: Vec<String> = (1..=11).map(|i| format!("header{i}")).collect();
    let mut headers: Vec<(&str, Value)> = names
        .iter()
        .enumerate()
        .map(|(i, name)| (name.as_str(), Value::from(format!("value{}", i + 1))))
        .collect();
    headers.push(("AWS.reserved", s("extra")));

    let attributes = sent_attributes(headers.clone());
    assert_eq!(10, attributes.len());

    let client = MockSqsClient::new();
    client.answer("receiveMessage", move |_| {
        Ok(receive_result(vec![Message {
            receipt_handle: Some("a".to_owned()),
            message_attributes: Some(attributes.clone()),
            ..test_message("1")
        }]))
    });
    let messages = my_queue_connection(&client, vec![])
        .get(1)
        .unwrap()
        .unwrap();
    assert!(loose_equals(
        &map_value(headers),
        &Value::Array(messages[0].headers.clone())
    ));
}

/// A connection with a visibility timeout of 30 seconds whose client
/// receives these batches of receipts.
fn expiring_connection(batches: &[&[&str]]) -> Connection {
    let mut batches: std::collections::VecDeque<Vec<Message>> = batches
        .iter()
        .map(|receipts| {
            receipts
                .iter()
                .map(|receipt| Message {
                    receipt_handle: Some((*receipt).to_owned()),
                    body: Some("foo".to_owned()),
                    ..Message::default()
                })
                .collect()
        })
        .collect();
    let client = MockSqsClient::new()
        .on("receiveMessage", Expect::exactly(2))
        .answer("receiveMessage", move |_| {
            Ok(receive_result(batches.pop_front().unwrap()))
        });
    my_queue_connection(&client, vec![("visibility_timeout", Value::Int(30))])
}

/// `array_column($connection->get($fetchSize), 'id')`.
fn receipts(connection: &Connection, fetch_size: i64) -> Vec<String> {
    connection
        .get(fetch_size)
        .unwrap()
        .unwrap()
        .into_iter()
        .map(|message| message.id)
        .collect()
}

#[test]
fn testGetDoesNotHandOutExpiredBufferedReceipts() {
    let _clock = clock::mock(1_766_000_000);
    let connection = expiring_connection(&[&["first", "expired"], &["fresh"]]);

    assert_eq!(vec!["first"], receipts(&connection, 1));
    clock::sleep(31);
    assert_eq!(vec!["fresh"], receipts(&connection, 1));
}

#[test]
fn testExpiredReceiptsAreDroppedPerBatch() {
    let _clock = clock::mock(1_766_000_000);
    let connection = expiring_connection(&[&["a1", "a2", "a3"], &["b1", "b2"]]);

    assert_eq!(vec!["a1"], receipts(&connection, 1));
    clock::sleep(20);
    assert_eq!(vec!["a2", "a3", "b1"], receipts(&connection, 3));
    clock::sleep(15);
    assert_eq!(vec!["b2"], receipts(&connection, 1));
}
