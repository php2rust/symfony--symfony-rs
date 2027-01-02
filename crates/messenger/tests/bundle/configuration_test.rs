//! Port of ConfigurationTest.php.
//!
//! Upstream: symfony/messenger Tests/DependencyInjection/ConfigurationTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, json, php_array};
use php2rs_rustfony_messenger::bundle::MessengerBundle;
use rstest::rstest;
use symfony_bundle_test::{assert_invalid_configuration, process as process_configs};
use symfony_config::definition::dumper::JsonSchemaDumper;
use symfony_config::definition::{Configuration, ConfigurationInterface as _};
use symfony_yaml::schema::{SchemaValidator, SchemaValidatorInterface as _};

fn process(config: PhpArray) -> PhpArray {
    process_configs(MessengerBundle, "messenger", vec![config.into()]).unwrap()
}

#[track_caller]
fn assert_invalid(message: &str, config: PhpArray) {
    let processed = process_configs(MessengerBundle, "messenger", vec![config.into()]);
    assert_invalid_configuration(message, processed);
}

/// `$array[$key]...`.
#[track_caller]
fn at(array: &PhpArray, path: &[&str]) -> Value {
    let mut value = Value::Array(array.clone());
    for key in path {
        let next = value.as_array().unwrap().get(&(*key).into()).cloned();
        value = next.unwrap();
    }
    value
}

#[test]
fn testDefaultConfig() {
    assert_eq!(
        php_array![
            "enabled" => true,
            "routing" => PhpArray::new(),
            "serializer" => php_array![
                "default_serializer" => "messenger.transport.native_php_serializer",
                "signing_secret" => PhpArray::new(),
                "symfony_serializer" => php_array![
                    "service" => Value::Null,
                    "format" => "json",
                    "context" => PhpArray::new(),
                ],
            ],
            "transports" => PhpArray::new(),
            "failure_transport" => Value::Null,
            "stop_worker_on_signals" => PhpArray::new(),
            "reject_redelivered_messages" => true,
            "deduplication" => php_array!["lock_factory" => Value::Null],
            "identity_stamps" => false,
            "default_bus" => Value::Null,
            "buses" => php_array![
                "messenger.bus.default" => php_array![
                    "default_middleware" => php_array![
                        "enabled" => true,
                        "allow_no_handlers" => false,
                        "allow_no_senders" => true,
                    ],
                    "middleware" => PhpArray::new(),
                    "messages" => PhpArray::new(),
                    "unwrap_exceptions" => false,
                ],
            ],
        ],
        process(PhpArray::new())
    );
}

#[test]
fn testItShowANiceMessageIfTwoBusesAreConfiguredButNoDefaultBus() {
    assert_invalid(
        "You must specify the \"default_bus\" if you define more than one bus.",
        php_array![
            "default_bus" => Value::Null,
            "buses" => php_array![
                "first_bus" => PhpArray::new(),
                "second_bus" => PhpArray::new(),
            ],
        ],
    );
}

#[test]
fn testItErrorsWhenDefaultBusDoesNotExist() {
    assert_invalid(
        "The specified default bus \"foo\" is not configured. Available buses are \"bar\", \"baz\".",
        php_array![
            "default_bus" => "foo",
            "buses" => php_array!["bar" => Value::Null, "baz" => Value::Null],
        ],
    );
}

#[test]
fn testClaimCheckConfiguration() {
    let config = process(php_array![
        "transports" => php_array![
            "async" => php_array![
                "dsn" => "in-memory:///",
                "claim_check" => php_array![
                    "cache_pool" => "app.claim_check_pool",
                    "max_size" => 200_000,
                ],
            ],
        ],
    ]);

    assert_eq!(
        Value::Array(php_array![
            "cache_pool" => "app.claim_check_pool",
            "max_size" => 200_000,
        ]),
        at(&config, &["transports", "async", "claim_check"])
    );
}

#[test]
fn testSignConfiguration() {
    let config = process(php_array![
        "transports" => php_array![
            "async" => php_array!["dsn" => "in-memory:///", "sign" => true],
            "sync" => "sync://",
        ],
    ]);

    assert_eq!(
        Value::Bool(true),
        at(&config, &["transports", "async", "sign"])
    );
    assert_eq!(
        Value::Bool(false),
        at(&config, &["transports", "sync", "sign"])
    );
}

#[test]
fn testOutboxConfiguration() {
    let config = process(php_array![
        "transports" => php_array![
            "orders" => php_array![
                "dsn" => "amqp://localhost/%2f/orders",
                "outbox" => "outbox",
            ],
            "outbox" => "doctrine://default?queue_name=outbox",
        ],
    ]);

    assert_eq!(
        Value::from("outbox"),
        at(&config, &["transports", "orders", "outbox"])
    );
    assert_eq!(
        Value::Null,
        at(&config, &["transports", "outbox", "outbox"])
    );
}

#[test]
fn testBusMiddlewareDontMerge() {
    let config = process_configs(
        MessengerBundle,
        "messenger",
        vec![
            Value::Array(php_array![
                "default_bus" => "existing_bus",
                "buses" => php_array![
                    "existing_bus" => php_array!["middleware" => "existing_bus.middleware"],
                    "common_bus" => php_array![
                        "default_middleware" => false,
                        "middleware" => "common_bus.old_middleware",
                    ],
                ],
            ]),
            Value::Array(php_array![
                "buses" => php_array![
                    "common_bus" => php_array!["middleware" => "common_bus.new_middleware"],
                    "new_bus" => php_array!["middleware" => "new_bus.middleware"],
                ],
            ]),
        ],
    )
    .unwrap();

    let bus = |enabled: bool, middleware: &str| {
        php_array![
            "default_middleware" => php_array!["enabled" => enabled, "allow_no_handlers" => false, "allow_no_senders" => true],
            "middleware" => php_array![php_array!["id" => middleware, "arguments" => PhpArray::new()]],
            "messages" => PhpArray::new(),
            "unwrap_exceptions" => false,
        ]
    };
    // assertEquals: the order of the keys does not count
    assert!(loose_equals(
        &Value::Array(php_array![
            "existing_bus" => bus(true, "existing_bus.middleware"),
            "common_bus" => bus(false, "common_bus.new_middleware"),
            "new_bus" => bus(true, "new_bus.middleware"),
        ]),
        &at(&config, &["buses"])
    ));
}

#[test]
fn testSigningSecretAcceptsASingleSecret() {
    let config = process(php_array!["serializer" => php_array!["signing_secret" => "s3cr3t"]]);

    assert_eq!(
        Value::Array(php_array!["s3cr3t"]),
        at(&config, &["serializer", "signing_secret"])
    );
}

#[test]
fn testSigningSecretIsOverriddenAcrossFiles() {
    let configs = vec![
        Value::Array(php_array!["serializer" => php_array!["signing_secret" => "old"]]),
        Value::Array(php_array![
            "serializer" => php_array!["signing_secret" => php_array!["new", "old"]],
        ]),
    ];
    let config = process_configs(MessengerBundle, "messenger", configs).unwrap();

    assert_eq!(
        Value::Array(php_array!["new", "old"]),
        at(&config, &["serializer", "signing_secret"])
    );
}

#[test]
fn testMiddlewareIdsWithDashesAreNotNormalized() {
    let config = process(php_array![
        "default_bus" => "command_bus",
        "buses" => php_array![
            "command_bus" => php_array![
                "middleware" => php_array!["app.my-middleware" => php_array!["foo"]],
            ],
            "query_bus" => php_array![
                "middleware" => php_array![php_array!["app.my-middleware" => php_array!["bar"]]],
            ],
        ],
    ]);

    for (bus, argument) in [("command_bus", "foo"), ("query_bus", "bar")] {
        assert_eq!(
            Value::Array(php_array![
                php_array!["id" => "app.my-middleware", "arguments" => php_array![argument]]
            ]),
            at(&config, &["buses", bus, "middleware"])
        );
    }
}

fn with_middleware(middleware: PhpArray) -> PhpArray {
    php_array!["buses" => php_array!["command_bus" => php_array!["middleware" => middleware]]]
}

/// `provideConfigsForTheJsonSchema()`.
#[rstest]
#[case::id(with_middleware(php_array!["doctrine_transaction"]), true)]
#[case::id_and_arguments(with_middleware(php_array![php_array!["id" => "doctrine_transaction", "arguments" => php_array!["custom"]]]), true)]
#[case::map_of_id_and_arguments(with_middleware(php_array![php_array!["doctrine_transaction" => php_array!["custom"]]]), true)]
#[case::unknown_option_of_the_bus(php_array!["buses" => php_array!["command_bus" => php_array!["middlewares" => PhpArray::new()]]], false)]
fn testTheJsonSchemaAcceptsTheDocumentedShapes(#[case] config: PhpArray, #[case] valid: bool) {
    static FILES: AtomicUsize = AtomicUsize::new(0);

    let tree = Configuration::new(Arc::new(MessengerBundle), None, "messenger")
        .get_config_tree_builder()
        .unwrap()
        .build_tree()
        .unwrap();
    let schema = JsonSchemaDumper::default()
        .dump(&tree, &PhpArray::new())
        .unwrap();
    let schema = json::encode(&Value::Array(schema), 0, 512).unwrap();
    let schema_file = std::env::temp_dir().join(format!(
        "sf_schema_messenger_{}_{}",
        std::process::id(),
        FILES.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::write(&schema_file, schema.json.unwrap()).unwrap();

    let errors = SchemaValidator::new().validate(
        &Value::Array(config),
        &schema_file.to_string_lossy().into_owned().into(),
        None,
    );
    std::fs::remove_file(&schema_file).unwrap();

    let errors = errors.unwrap();
    assert_eq!(valid, errors.is_empty(), "{errors:?}");
}
