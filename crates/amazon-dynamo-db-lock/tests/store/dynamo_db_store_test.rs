//! Upstream: symfony/amazon-dynamo-db-lock Tests/Store/DynamoDbStoreTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_aws_core::SharedHttpClient;
use async_aws_core::configuration::Configuration;
use async_aws_dynamo_db::DynamoDbClient;
use php2rs_compatibility_tools::value::{Key as ArrayKey, PhpArray, Value, json};
use php2rs_rustfony_amazon_dynamo_db_lock::{ClientOrDsn, DynamoDbStore};
use symfony_http_client::ResponseFactory;
use symfony_http_client::mock_http_client::{MockHttpClient, Returned};
use symfony_http_client::response::mock_response::MockResponse;
use symfony_lock::exception::Exception;
use symfony_lock::key::Key;
use symfony_lock::persisting_store_interface::PersistingStoreInterface as _;

const CLASS: &str = "Symfony\\Component\\Lock\\Bridge\\DynamoDb\\Tests\\Store\\DynamoDbStoreTest";

/// `#[Before] createMockHttpClient()`: `new MockHttpClient([])`.
fn http_client() -> SharedHttpClient {
    Arc::new(MockHttpClient::new(
        ResponseFactory::sequence(Vec::new()),
        None,
    ))
}

/// A PHP array of string keys.
fn array(pairs: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, value.clone());
    }
    array
}

/// `new DynamoDbStore($dsn, $options)` with the `http_client` option.
fn from_dsn(
    dsn: &str,
    options: &[(&str, Value)],
    http: Option<&SharedHttpClient>,
) -> Result<DynamoDbStore, Exception> {
    DynamoDbStore::new(
        ClientOrDsn::Dsn(dsn),
        &array(options),
        http.cloned(),
        DynamoDbStore::DEFAULT_INITIAL_TTL,
    )
}

/// `new DynamoDbStore(new DynamoDbClient($configuration, null,
/// $httpClient), $options)`.
fn from_client(
    configuration: &[(&str, Value)],
    http: &SharedHttpClient,
    options: &[(&str, Value)],
) -> DynamoDbStore {
    let client = DynamoDbClient::new(
        Configuration::create(&array(configuration)).unwrap(),
        None,
        Some(Arc::clone(http)),
        None,
    )
    .unwrap();
    DynamoDbStore::new(
        ClientOrDsn::Client(client),
        &array(options),
        None,
        DynamoDbStore::DEFAULT_INITIAL_TTL,
    )
    .unwrap()
}

/// `['region' => $region, 'accessKeyId' => null, 'accessKeySecret' =>
/// null]` and an optional endpoint.
fn configuration(region: Option<&str>, endpoint: Option<&str>) -> Vec<(&'static str, Value)> {
    let mut configuration = vec![("region", region.map_or(Value::Null, Value::from))];
    if let Some(endpoint) = endpoint {
        configuration.push(("endpoint", Value::from(endpoint)));
    }
    configuration.push(("accessKeyId", Value::Null));
    configuration.push(("accessKeySecret", Value::Null));
    configuration
}

fn table(name: &str) -> Vec<(&'static str, Value)> {
    vec![("table_name", Value::from(name))]
}

/// `expectException(\InvalidArgumentException::class)`.
fn assert_invalid_argument(result: Result<DynamoDbStore, Exception>) -> Exception {
    let error = result.unwrap_err();
    assert!(
        error.is_a("InvalidArgumentException"),
        "{}",
        error.class_name()
    );
    error
}

#[test]
fn testExtraOptions() {
    let mut options = PhpArray::new();
    options.push(Value::from("extra_key")).unwrap();
    assert_invalid_argument(DynamoDbStore::new(
        ClientOrDsn::Dsn("dynamodb://default/lock_keys"),
        &options,
        None,
        DynamoDbStore::DEFAULT_INITIAL_TTL,
    ));
}

#[test]
fn testExtraParamsInQuery() {
    assert_invalid_argument(from_dsn(
        "dynamodb://default/lock_keys?extra_param=some_value",
        &[],
        None,
    ));
}

#[test]
fn testFromInvalidDsn() {
    let error = assert_invalid_argument(from_dsn("dynamodb://", &[], None));
    assert_eq!(error.message(), "The given Amazon DynamoDB DSN is invalid.");
}

#[test]
fn testFromUnsupportedDsn() {
    let error = assert_invalid_argument(from_dsn("unsupported://", &[], None));
    assert_eq!(error.message(), "Unsupported DSN for DynamoDB.");
}

#[test]
fn testFromDsn() {
    let http = http_client();
    assert_eq!(
        from_client(&configuration(None, None), &http, &table("table")),
        from_dsn("dynamodb://default/table", &[], Some(&http)).unwrap()
    );
}

#[test]
fn testDsnPrecedence() {
    let http = http_client();
    assert_eq!(
        from_client(
            &[
                ("region", Value::from("us-east-2")),
                ("accessKeyId", Value::from("key_dsn")),
                ("accessKeySecret", Value::from("secret_dsn")),
            ],
            &http,
            &table("table_dsn")
        ),
        from_dsn(
            "dynamodb://key_dsn:secret_dsn@default/table_dsn?region=us-east-2",
            &[
                ("region", Value::from("eu-west-3")),
                ("table_name", Value::from("table_options")),
            ],
            Some(&http)
        )
        .unwrap()
    );
}

#[test]
fn testFromDsnWithRegion() {
    let http = http_client();
    assert_eq!(
        from_client(
            &configuration(Some("us-west-2"), None),
            &http,
            &table("table")
        ),
        from_dsn(
            "dynamodb://default/table?region=us-west-2",
            &[],
            Some(&http)
        )
        .unwrap()
    );
}

#[test]
fn testFromDsnWithCustomEndpoint() {
    let http = http_client();
    assert_eq!(
        from_client(
            &configuration(None, Some("https://localhost")),
            &http,
            &table("table")
        ),
        from_dsn("dynamodb://localhost/table", &[], Some(&http)).unwrap()
    );
}

#[test]
fn testFromDsnWithSslMode() {
    let http = http_client();
    assert_eq!(
        from_client(
            &configuration(None, Some("http://localhost")),
            &http,
            &table("table")
        ),
        from_dsn(
            "dynamodb://localhost/table?sslmode=disable",
            &[],
            Some(&http)
        )
        .unwrap()
    );
}

#[test]
fn testFromDsnWithSslModeOnDefault() {
    let http = http_client();
    assert_eq!(
        from_client(&configuration(None, None), &http, &table("table")),
        from_dsn("dynamodb://default/table?sslmode=disable", &[], Some(&http)).unwrap()
    );
}

#[test]
fn testFromDsnWithCustomEndpointAndPort() {
    let http = http_client();
    assert_eq!(
        from_client(
            &configuration(None, Some("https://localhost:1234")),
            &http,
            &table("table")
        ),
        from_dsn("dynamodb://localhost:1234/table", &[], Some(&http)).unwrap()
    );
}

#[test]
fn testFromDsnWithQueryOptions() {
    let http = http_client();
    assert_eq!(
        from_client(
            &configuration(None, None),
            &http,
            &[
                ("table_name", Value::from("table")),
                ("id_attr", Value::from("id_dsn")),
            ]
        ),
        from_dsn("dynamodb://default/table?id_attr=id_dsn", &[], Some(&http)).unwrap()
    );
}

#[test]
fn testFromDsnWithTableNameOption() {
    let http = http_client();
    assert_eq!(
        from_client(&configuration(None, None), &http, &table("table")),
        from_dsn("dynamodb://default", &table("table"), Some(&http)).unwrap()
    );

    assert_eq!(
        from_client(&configuration(None, None), &http, &table("table")),
        from_dsn(
            "dynamodb://default/table",
            &table("table_ignored"),
            Some(&http)
        )
        .unwrap()
    );
}

#[test]
fn testFromDsnWithInvalidQueryString() {
    let error = assert_invalid_argument(from_dsn("dynamodb://default?foo=s3cr3t", &[], None));
    assert!(
        error.message().starts_with(
            "Unknown option found in DSN: [foo]. Allowed options are [session_token, "
        ),
        "{}",
        error.message()
    );
}

#[test]
fn testFromDsnWithInvalidOption() {
    let error = assert_invalid_argument(from_dsn(
        "dynamodb://default",
        &[("bar", Value::from("s3cr3t"))],
        None,
    ));
    assert!(
        error
            .message()
            .starts_with("Unknown option found: [bar]. Allowed options are [session_token, "),
        "{}",
        error.message()
    );
}

#[test]
fn testFromDsnWithInvalidQueryStringAndOption() {
    let error = assert_invalid_argument(from_dsn(
        "dynamodb://default?foo=s3cr3t",
        &[("bar", Value::from("s3cr3t"))],
        None,
    ));
    assert!(
        error
            .message()
            .starts_with("Unknown option found: [bar]. Allowed options are [session_token, "),
        "{}",
        error.message()
    );
}

/// `$this->createClient($httpClient)`.
fn create_client(http: SharedHttpClient) -> DynamoDbClient {
    DynamoDbClient::new(
        Configuration::create(&array(&[
            ("region", Value::from("us-east-1")),
            ("accessKeyId", Value::from("key")),
            ("accessKeySecret", Value::from("secret")),
        ]))
        .unwrap(),
        None,
        Some(http),
        None,
    )
    .unwrap()
}

/// `['response_headers' => ['content-type' => 'application/x-amz-json-1.0']]`
/// and an optional status.
fn json_info(http_code: Option<i64>) -> PhpArray {
    let mut headers = PhpArray::new();
    headers.insert("content-type", Value::from("application/x-amz-json-1.0"));
    let mut info = PhpArray::new();
    if let Some(code) = http_code {
        info.insert("http_code", Value::Int(code));
    }
    info.insert("response_headers", Value::Array(headers));
    info
}

/// `$array[$a][$b]...`.
fn at(value: &Value, path: &[&str]) -> Value {
    path.iter().fold(value.clone(), |value, key| match value {
        Value::Array(array) => array
            .get(&ArrayKey::from(*key))
            .cloned()
            .unwrap_or(Value::Null),
        _ => Value::Null,
    })
}

#[test]
fn testRefreshIsScopedToTheOwnerToken() {
    let requests: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&requests);
    let http: SharedHttpClient = Arc::new(MockHttpClient::new(
        ResponseFactory::callback(move |_, _, options| {
            let body = options
                .get(&ArrayKey::from("body"))
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            seen.lock()
                .unwrap()
                .push(json::decode_assoc(body.as_bytes(), 512, false).unwrap());
            Ok(Returned::from(MockResponse::new(
                b"{}".to_vec(),
                json_info(None),
            )))
        }),
        None,
    ));

    let store = DynamoDbStore::new(
        ClientOrDsn::Client(create_client(http)),
        &array(&table("table")),
        None,
        DynamoDbStore::DEFAULT_INITIAL_TTL,
    )
    .unwrap();

    let key = Key::new(format!("{CLASS}::testRefreshIsScopedToTheOwnerToken"));
    store.save(&key).unwrap();
    store.put_off_expiration(&key, 30.0).unwrap();

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        at(&requests[1], &["ConditionExpression"]),
        Value::from("#token = :token")
    );
    assert_eq!(
        at(&requests[1], &["ExpressionAttributeNames"]),
        Value::Array(array(&[("#token", Value::from("key_token"))]))
    );
    assert_eq!(
        at(&requests[1], &["ExpressionAttributeValues"]),
        Value::Array(array(&[(
            ":token",
            at(&requests[0], &["Item", "key_token"])
        )]))
    );
}

#[test]
fn testRefreshOfALockHeldBySomeoneElse() {
    let body = json::encode(
        &Value::Array(array(&[
            (
                "__type",
                Value::from("com.amazonaws.dynamodb.v20120810#ConditionalCheckFailedException"),
            ),
            ("message", Value::from("The conditional request failed")),
        ])),
        0,
        512,
    )
    .unwrap()
    .json
    .unwrap();
    let requests = AtomicUsize::new(0);
    let mock = Arc::new(MockHttpClient::new(
        ResponseFactory::callback(move |_, _, _| {
            Ok(Returned::from(
                if requests.fetch_add(1, Ordering::SeqCst) > 0 {
                    MockResponse::new(body.clone().into_bytes(), json_info(Some(400)))
                } else {
                    MockResponse::new(b"{}".to_vec(), json_info(None))
                },
            ))
        }),
        None,
    ));
    let http: SharedHttpClient = Arc::clone(&mock) as SharedHttpClient;

    let store = DynamoDbStore::new(
        ClientOrDsn::Client(create_client(http)),
        &array(&table("table")),
        None,
        DynamoDbStore::DEFAULT_INITIAL_TTL,
    )
    .unwrap();

    let key = Key::new(format!("{CLASS}::testRefreshOfALockHeldBySomeoneElse"));
    store.save(&key).unwrap();

    let e = store.put_off_expiration(&key, 30.0).unwrap_err();
    assert!(e.is_conflicted(), "{e:?}");

    assert_eq!(2, mock.get_requests_count());
}

#[test]
fn testDeleteIsScopedToTheOwnerToken() {
    let requests: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&requests);
    let http: SharedHttpClient = Arc::new(MockHttpClient::new(
        ResponseFactory::callback(move |_, _, options| {
            let body = options
                .get(&ArrayKey::from("body"))
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            seen.lock()
                .unwrap()
                .push(json::decode_assoc(body.as_bytes(), 512, false).unwrap());
            Ok(Returned::from(MockResponse::new(
                b"{}".to_vec(),
                json_info(None),
            )))
        }),
        None,
    ));

    let store = DynamoDbStore::new(
        ClientOrDsn::Client(create_client(http)),
        &array(&table("table")),
        None,
        DynamoDbStore::DEFAULT_INITIAL_TTL,
    )
    .unwrap();

    let key = Key::new(format!("{CLASS}::testDeleteIsScopedToTheOwnerToken"));
    store.save(&key).unwrap();
    store.delete(&key).unwrap();

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        at(&requests[1], &["ConditionExpression"]),
        Value::from("#token = :token")
    );
    assert_eq!(
        at(&requests[1], &["ExpressionAttributeNames"]),
        Value::Array(array(&[("#token", Value::from("key_token"))]))
    );
    assert_eq!(
        at(&requests[0], &["Item", "key_token", "S"]),
        at(&requests[1], &["ExpressionAttributeValues", ":token", "S"])
    );
}

#[test]
fn testDeleteOfALockHeldBySomeoneElseIsIgnored() {
    let body = json::encode(
        &Value::Array(array(&[
            (
                "__type",
                Value::from("com.amazonaws.dynamodb.v20120810#ConditionalCheckFailedException"),
            ),
            ("message", Value::from("The conditional request failed")),
        ])),
        0,
        512,
    )
    .unwrap()
    .json
    .unwrap();
    let mock = Arc::new(MockHttpClient::new(
        ResponseFactory::callback(move |_, _, options| {
            let sent = options
                .get(&ArrayKey::from("body"))
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            let sent = json::decode_assoc(sent.as_bytes(), 512, false).unwrap();
            Ok(Returned::from(if at(&sent, &["Item"]).is_null() {
                MockResponse::new(body.clone().into_bytes(), json_info(Some(400)))
            } else {
                MockResponse::new(b"{}".to_vec(), json_info(None))
            }))
        }),
        None,
    ));
    let http: SharedHttpClient = Arc::clone(&mock) as SharedHttpClient;

    let store = DynamoDbStore::new(
        ClientOrDsn::Client(create_client(http)),
        &array(&table("table")),
        None,
        DynamoDbStore::DEFAULT_INITIAL_TTL,
    )
    .unwrap();

    let key = Key::new(format!(
        "{CLASS}::testDeleteOfALockHeldBySomeoneElseIsIgnored"
    ));
    store.save(&key).unwrap();
    store.delete(&key).unwrap();

    assert_eq!(2, mock.get_requests_count());
}

/// A store on `new MockHttpClient([])`, and the client.
fn store_without_responses() -> (DynamoDbStore, Arc<MockHttpClient>) {
    let mock = Arc::new(MockHttpClient::new(
        ResponseFactory::sequence(Vec::new()),
        None,
    ));
    let store = DynamoDbStore::new(
        ClientOrDsn::Client(create_client(Arc::clone(&mock) as SharedHttpClient)),
        &array(&table("table")),
        None,
        DynamoDbStore::DEFAULT_INITIAL_TTL,
    )
    .unwrap();
    (store, mock)
}

#[test]
fn testExistsWithoutStateDoesNotSendRequest() {
    let (store, http) = store_without_responses();

    let key = Key::new(format!("{CLASS}::testExistsWithoutStateDoesNotSendRequest"));
    assert!(!store.exists(&key).unwrap());
    assert_eq!(0, http.get_requests_count());
}

#[test]
fn testDeleteWithoutStateDoesNotSendRequest() {
    let (store, http) = store_without_responses();

    let key = Key::new(format!("{CLASS}::testDeleteWithoutStateDoesNotSendRequest"));
    store.delete(&key).unwrap();
    assert_eq!(0, http.get_requests_count());
}

#[test]
fn testPutOffExpirationWithoutStateThrows() {
    let (store, http) = store_without_responses();

    let key = Key::new(format!("{CLASS}::testPutOffExpirationWithoutStateThrows"));
    let e = store
        .put_off_expiration(&key, 10.0)
        .expect_err("The store should not extend a lock that the key does not own.");
    assert!(e.is_conflicted(), "{e:?}");

    assert_eq!(0, http.get_requests_count());
}

#[test]
fn testFromDsnWithSsl() {
    let http = http_client();
    assert_eq!(
        from_client(
            &configuration(None, Some("http://localhost")),
            &http,
            &table("table")
        ),
        from_dsn("dynamodb://localhost/table?ssl=false", &[], Some(&http)).unwrap()
    );
}

#[test]
fn testFromDsnWithSslTakingPrecedenceOverSslMode() {
    let http = http_client();
    assert_eq!(
        from_client(
            &configuration(None, Some("https://localhost")),
            &http,
            &table("table")
        ),
        from_dsn(
            "dynamodb://localhost/table?ssl=true&sslmode=disable",
            &[],
            Some(&http)
        )
        .unwrap()
    );
}

#[test]
fn testFromDsnWithInvalidSsl() {
    let http = http_client();
    let e = from_dsn("dynamodb://localhost/table?ssl=nope", &[], Some(&http)).unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
    assert_eq!(
        "Invalid value for the \"ssl\" option of the \"dynamodb\" DSN, expected a boolean.",
        e.message()
    );
}
