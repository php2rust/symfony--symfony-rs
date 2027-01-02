//! Port of Tests/DependencyInjection/ConfigurationTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client Tests/DependencyInjection/ConfigurationTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_client::bundle::HttpClientBundle;
use symfony_bundle_test::{assert_invalid_configuration, process as process_configs};
use symfony_config::Error;
use symfony_dependency_injection::bundle_support::config;

fn try_process(configs: Vec<PhpArray>) -> Result<PhpArray, Error> {
    process_configs(
        HttpClientBundle::default(),
        "http_client",
        configs.into_iter().map(Value::Array).collect(),
    )
}

/// `$this->process($config)`.
#[track_caller]
fn process(config: PhpArray) -> Value {
    Value::Array(try_process(vec![config]).expect("a valid configuration"))
}

/// `$config[$keys[0]][$keys[1]]...`.
fn at(config: &Value, keys: &[&str]) -> Value {
    keys.iter()
        .fold(config.clone(), |value, key| config::at(&value, key).clone())
}

/// `['default_options' => ['retry_failed' => ['http_codes' => $codes]]]`.
fn http_codes(codes: PhpArray) -> PhpArray {
    php_array![
        "default_options" => php_array![
            "retry_failed" => php_array!["http_codes" => codes],
        ],
    ]
}

fn processed_http_codes(codes: PhpArray) -> Value {
    at(
        &process(http_codes(codes)),
        &["default_options", "retry_failed", "http_codes"],
    )
}

fn methods(methods: &[&str]) -> PhpArray {
    php_array!["methods" => config::strings(methods)]
}

#[test]
fn testDefaultConfig() {
    assert_eq!(
        Value::Array(php_array![
            "enabled" => true,
            "recorder" => php_array![
                "enabled" => Value::Null,
                "redactor" => Value::Null,
                "redact" => PhpArray::new(),
                "redact_except" => PhpArray::new(),
            ],
            "scoped_clients" => PhpArray::new(),
        ]),
        process(PhpArray::new())
    );
}

#[test]
fn testRecorderShortcuts() {
    let enabled = |config: Value| at(&config, &["recorder", "enabled"]);
    let redact = php_array!["redact" => php_array!["pin"]];

    assert_eq!(
        Value::Bool(true),
        enabled(process(php_array!["recorder" => true]))
    );
    assert_eq!(
        Value::Bool(true),
        enabled(process(php_array!["recorder" => Value::Null]))
    );
    assert_eq!(
        Value::Bool(false),
        enabled(process(php_array!["recorder" => false]))
    );
    assert_eq!(
        Value::Null,
        enabled(process(php_array!["recorder" => redact.clone()]))
    );
    assert_eq!(
        Value::Bool(false),
        enabled(process(php_array![
            "recorder" => php_array!["enabled" => false, "redact" => php_array!["pin"]],
        ]))
    );
    let merged = try_process(vec![
        php_array!["recorder" => redact],
        php_array!["recorder" => php_array!["redact_except" => php_array!["code"]]],
    ])
    .expect("a valid configuration");
    assert_eq!(Value::Null, enabled(Value::Array(merged)));
}

#[test]
fn testScopedClientsInheritRateLimiterAndRetryFailedConfiguration() {
    let config = process(php_array![
        "default_options" => php_array![
            "rate_limiter" => "default_limiter",
            "retry_failed" => php_array!["max_retries" => 77],
        ],
        "scoped_clients" => php_array![
            "foo" => php_array!["base_uri" => "http://example.com"],
            "bar" => php_array![
                "base_uri" => "http://example.com",
                "rate_limiter" => true,
                "retry_failed" => true,
            ],
            "baz" => php_array![
                "base_uri" => "http://example.com",
                "rate_limiter" => false,
                "retry_failed" => false,
            ],
            "qux" => php_array![
                "base_uri" => "http://example.com",
                "rate_limiter" => "foo_limiter",
                "retry_failed" => php_array!["max_retries" => 88, "delay" => 999],
            ],
            "quux" => "http://example.com",
        ],
    ]);

    assert_eq!(
        at(&config, &["scoped_clients", "foo"]),
        at(&config, &["scoped_clients", "quux"])
    );

    for (name, rate_limiter, enabled, max_retries, delay) in [
        ("foo", Value::from("default_limiter"), true, 77, 1000),
        ("bar", Value::from("default_limiter"), true, 77, 1000),
        ("baz", Value::Null, false, 3, 1000),
        ("qux", Value::from("foo_limiter"), true, 88, 999),
    ] {
        let client = at(&config, &["scoped_clients", name]);
        assert_eq!(rate_limiter, at(&client, &["rate_limiter"]), "{name}");
        let retry = |key: &str| at(&client, &["retry_failed", key]);
        assert_eq!(Value::Bool(enabled), retry("enabled"), "{name}");
        assert_eq!(Value::Int(max_retries), retry("max_retries"), "{name}");
        assert_eq!(Value::Int(delay), retry("delay"), "{name}");
    }
}

#[test]
fn testAScopedClientNeedsAScopeOrABaseUri() {
    assert_invalid_configuration(
        "Either \"scope\" or \"base_uri\" should be defined.",
        try_process(vec![php_array![
            "scoped_clients" => php_array!["foo" => php_array!["timeout" => 3]],
        ]]),
    );
}

#[test]
fn testRetryBaseUrisRequireRetriesToBeEnabled() {
    assert_invalid_configuration(
        "The \"base_uris\" option requires retries to be enabled.",
        try_process(vec![php_array![
            "default_options" => php_array![
                "retry_failed" => php_array![
                    "enabled" => false,
                    "base_uris" => php_array!["http://example.com"],
                ],
            ],
        ]]),
    );
}

#[test]
fn testRetryFailedHttpCodesKeyedByCode() {
    let codes = php_array![
        429 => php_array!["methods" => php_array!["get"]],
        500 => php_array!["methods" => "HEAD"],
        502 => php_array!["GET"],
        503 => true,
        504 => php_array!["code" => 504, "methods" => php_array!["GET"]],
        507 => "get",
    ];
    let mut config = http_codes(codes.clone());
    config.insert(
        "scoped_clients",
        Value::Array(php_array![
            "foo" => php_array![
                "base_uri" => "http://example.com",
                "retry_failed" => php_array!["http_codes" => codes],
            ],
        ]),
    );

    let config = process(config);

    let expected = Value::Array(php_array![
        429 => methods(&["GET"]),
        500 => methods(&["HEAD"]),
        502 => methods(&["GET"]),
        503 => methods(&[]),
        504 => methods(&["GET"]),
        507 => methods(&["GET"]),
    ]);
    assert_eq!(
        expected,
        at(&config, &["default_options", "retry_failed", "http_codes"])
    );
    assert_eq!(
        expected,
        at(
            &config,
            &["scoped_clients", "foo", "retry_failed", "http_codes"]
        )
    );
}

#[test]
fn testRetryFailedHttpCodesListItemsRequireTheCode() {
    assert_invalid_configuration(
        "The attribute \"code\" must be set for path \"http_client.default_options.retry_failed.http_codes\".",
        try_process(vec![http_codes(php_array![
            php_array!["code" => 429],
            php_array!["methods" => php_array!["GET"]],
        ])]),
    );
}

#[test]
fn testRetryFailedHttpCodesAcceptsTheDocumentedForms() {
    assert_eq!(
        Value::Array(php_array![
            0 => methods(&["GET", "HEAD"]),
            429 => methods(&[]),
            500 => methods(&["GET", "HEAD"]),
        ]),
        processed_http_codes(php_array![
            0 => php_array!["GET", "HEAD"],
            429 => true,
            500 => php_array!["GET", "HEAD"],
        ])
    );

    assert_eq!(
        Value::Array(php_array![429 => methods(&[]), 500 => methods(&[])]),
        processed_http_codes(php_array![429, 500])
    );

    assert_eq!(
        Value::Array(php_array![429 => methods(&["GET"])]),
        processed_http_codes(php_array![
            php_array!["code" => 429, "methods" => php_array!["GET"]],
        ])
    );
}

#[test]
fn testRetryFailedHttpCodesRejectsATypoOnAnExplicitItem() {
    assert_invalid_configuration(
        "Unrecognized option \"typo\" under \"http_client.default_options.retry_failed.http_codes.429\"",
        try_process(vec![http_codes(php_array![
            php_array!["code" => 429, "typo" => "GET"],
        ])]),
    );
}

#[test]
fn testRetryFailedHttpCodesRejectsAValueKeyOnAnExplicitItem() {
    assert_invalid_configuration(
        "Invalid type for path \"http_client.default_options.retry_failed.http_codes.429\". Expected \"array\", but got \"int\"",
        try_process(vec![http_codes(php_array![
            php_array!["code" => 429, "value" => 500],
        ])]),
    );
}
