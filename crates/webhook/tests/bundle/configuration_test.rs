//! Port of `Tests/DependencyInjection/ConfigurationTest.php`.
//!
//! Upstream: symfony/webhook Tests/DependencyInjection/ConfigurationTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_webhook::bundle::WebhookBundle;
use symfony_bundle_test::assert_invalid_configuration;
use symfony_dependency_injection::bundle_support::config;

fn try_process(config: PhpArray) -> Result<PhpArray, symfony_config::Error> {
    symfony_bundle_test::process(WebhookBundle, "webhook", vec![Value::Array(config)])
}

fn process(config: PhpArray) -> PhpArray {
    try_process(config).expect("a valid configuration")
}

#[test]
fn testDefaultConfig() {
    assert_eq!(
        php_array![
            "enabled" => true,
            "message_bus" => "messenger.default_bus",
            "http_client" => "http_client",
            "no_private_network" => php_array![
                "enabled" => false,
                "subnets" => Value::Null,
                "allow_list" => PhpArray::new(),
            ],
            "event_header_name" => "Webhook-Event",
            "id_header_name" => "Webhook-Id",
            "timestamp_header_name" => "Webhook-Timestamp",
            "signature_header_name" => "Webhook-Signature",
            "signing_algorithm" => "sha256",
            "signature_format" => "legacy",
            "timestamp_tolerance" => 300,
            "routing" => PhpArray::new(),
        ],
        process(PhpArray::new())
    );
}

#[test]
fn testRoutingKeysAreNotNormalized() {
    let routing = || {
        php_array![
            "mailer-provider" => php_array![
                "service" => "mailer.webhook.request_parser.mailgun",
                "secret" => "the-secret",
            ],
        ]
    };
    let config = process(php_array!["routing" => routing()]);

    assert_eq!(&Value::Array(routing()), config::get(&config, "routing"));
}

#[test]
fn testTheSecretDefaultsToAnEmptyString() {
    let config = process(php_array![
        "routing" => php_array!["test" => php_array!["service" => "parser"]],
    ]);

    let routing = config::array(&config, "routing");
    let test = config::array(&routing, "test");
    assert_eq!(&Value::from(""), config::get(&test, "secret"));
}

#[test]
fn testASingleSubnetCanBeGivenAsAString() {
    let config = process(php_array![
        "no_private_network" => php_array![
            "subnets" => "10.0.0.0/8",
            "allow_list" => "10.1.2.3",
        ],
    ]);

    let no_private_network = config::array(&config, "no_private_network");
    assert_eq!(
        php_array!["10.0.0.0/8"],
        config::array(&no_private_network, "subnets")
    );
    assert_eq!(
        php_array!["10.1.2.3"],
        config::array(&no_private_network, "allow_list")
    );
    assert_eq!(
        &Value::Bool(true),
        config::get(&no_private_network, "enabled")
    );
}

#[test]
fn testUnknownSignatureFormatsAreRejected() {
    assert_invalid_configuration(
        "The value \"v2\" is not allowed for path \"webhook.signature_format\".",
        try_process(php_array!["signature_format" => "v2"]),
    );
}

#[test]
fn testNegativeTimestampTolerancesAreRejected() {
    assert_invalid_configuration(
        "The value -1 is too small for path \"webhook.timestamp_tolerance\". Should be greater than or equal to 0",
        try_process(php_array!["timestamp_tolerance" => -1]),
    );
}
