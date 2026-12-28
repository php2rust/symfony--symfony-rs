//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\ConfigurationTest.php.
//!
//! The class registry is `FrameworkBundle`'s test environment, without
//! `FullStack`.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/ConfigurationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::dependency_injection::Configuration;
use rstest::rstest;
use symfony_config::{Error, Processor};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

/// The classes of `FrameworkBundle`'s test environment that the tree asks
/// for.
fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class("Symfony\\Component\\Form\\Form"));
    Arc::new(registry)
}

/// `new Configuration()`.
fn configuration() -> Configuration {
    symfony_config::composer::set_installed_versions([(
        "symfony/framework-bundle",
        Some("8.2.2.0"),
    )]);
    Configuration::new(None, classes())
}

/// `(new Processor())->processConfiguration(new Configuration(), $configs)`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the configs are built in the call, as upstream does"
)]
fn process(configs: PhpArray) -> Result<PhpArray, Error> {
    Processor::new().process_configuration(&configuration(), &configs)
}

/// `$config[$k1][$k2]...`.
fn at(config: &PhpArray, path: &[&str]) -> Value {
    let mut current = Value::Array(config.clone());
    for key in path {
        current = current
            .as_array()
            .and_then(|a| a.get(&Key::from(*key)))
            .cloned()
            .unwrap_or_else(|| panic!("no {key} in {path:?}"));
    }
    current
}

/// `expectException(InvalidConfigurationException::class)` and
/// `expectExceptionMessage($message)`.
fn assert_invalid(result: Result<PhpArray, Error>, message: &str) {
    let e = result.expect_err("an InvalidConfigurationException");
    assert!(e.class().is_invalid_configuration(), "{:?}", e.class());
    let actual = String::from_utf8_lossy(e.get_message()).into_owned();
    assert!(
        actual.contains(message),
        "{actual:?} does not contain {message:?}"
    );
}

/// PHPUnit's `assertSame()` for arrays: keys in order, values identical.
fn same(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Array(e), Value::Array(a)) => {
            e.len() == a.len()
                && e.iter()
                    .zip(a.iter())
                    .all(|((ke, ve), (ka, va))| ke == ka && same(ve, va))
        }
        _ => expected.identical(actual),
    }
}

fn assert_same(expected: impl Into<Value>, actual: &Value) {
    let expected = expected.into();
    assert!(same(&expected, actual), "{expected:?} !== {actual:?}");
}

fn assert_equals(expected: impl Into<Value>, actual: &Value) {
    let expected = expected.into();
    assert!(
        phpunit_equals(&expected, actual),
        "{expected:?} != {actual:?}"
    );
}

#[test]
fn testDefaultConfig() {
    let config = process(php_array![php_array!["secret" => "s3cr3t"]]).unwrap();
    assert_equals(get_bundle_default_config(), &Value::Array(config));
}

#[rstest]
#[case::mapping(php_array![404 => Value::Null, 400 => php_array!["^/foo", "^/bar"]])]
#[case::mapping_with_an_explicit_empty_list(php_array![
    404 => PhpArray::new(),
    400 => php_array!["^/foo", "^/bar"],
])]
#[case::mapping_with_true(php_array![404 => true, 400 => php_array!["^/foo", "^/bar"]])]
#[case::mixed_forms(php_array![0 => 404, 400 => php_array!["^/foo", "^/bar"]])]
fn testProfilerExcludedHttpCodesAreNormalized(#[case] excluded_http_codes: PhpArray) {
    let config = process(php_array![
        php_array!["profiler" => php_array!["excluded_http_codes" => excluded_http_codes]]
    ])
    .unwrap();
    assert_same(
        php_array![
            404 => PhpArray::new(),
            400 => php_array!["^/foo", "^/bar"],
        ],
        &at(&config, &["profiler", "excluded_http_codes"]),
    );
}

#[test]
fn testProfilerExcludedHttpCodesAcceptsABareStatusCode() {
    let config = process(php_array![
        php_array!["profiler" => php_array!["excluded_http_codes" => 404]],
    ])
    .unwrap();
    assert_same(
        php_array![404 => PhpArray::new()],
        &at(&config, &["profiler", "excluded_http_codes"]),
    );
}

#[test]
fn testProfilerExcludedHttpCodesAcceptsASinglePathAsAString() {
    let config = process(php_array![php_array![
        "profiler" => php_array!["excluded_http_codes" => php_array![404 => "^/foo"]],
    ],])
    .unwrap();
    assert_same(
        php_array![404 => php_array!["^/foo"]],
        &at(&config, &["profiler", "excluded_http_codes"]),
    );
}

#[test]
fn testProfilerExcludedHttpCodesDoNotReadTheStatusCodeFromThePaths() {
    let config = process(php_array![php_array![
        "profiler" => php_array![
            "excluded_http_codes" => php_array![404 => php_array!["code" => "^/foo"]],
        ],
    ],])
    .unwrap();
    let codes = at(&config, &["profiler", "excluded_http_codes"]);
    let codes = codes.as_array().unwrap();
    assert_eq!(
        vec![Key::Int(404)],
        codes.keys().cloned().collect::<Vec<_>>()
    );
    let paths = codes.get(&Key::Int(404)).unwrap().as_array().unwrap();
    assert_same(
        php_array!["^/foo"],
        &Value::Array(PhpArray::list(paths.values().cloned())),
    );
}

#[test]
fn testProfilerExcludedHttpCodesSkipsCodesDisabledWithFalse() {
    let config = process(php_array![php_array![
        "profiler" => php_array![
            "excluded_http_codes" => php_array![404 => false, 400 => Value::Null],
        ],
    ],])
    .unwrap();
    assert_same(
        php_array![400 => PhpArray::new()],
        &at(&config, &["profiler", "excluded_http_codes"]),
    );
}

#[test]
fn testProfilerExcludedHttpCodesAreOverriddenAcrossFiles() {
    let config = process(php_array![
        php_array![
            "profiler" => php_array!["excluded_http_codes" => php_array![404]],
        ],
        php_array![
            "profiler" => php_array![
                "excluded_http_codes" => php_array![404 => php_array!["^/api"]],
            ],
        ],
    ])
    .unwrap();
    assert_same(
        php_array![404 => php_array!["^/api"]],
        &at(&config, &["profiler", "excluded_http_codes"]),
    );
}

#[test]
fn testProfilerExcludedPathsAcceptsABareRegularExpression() {
    let config = process(php_array![php_array![
        "profiler" => php_array!["excluded_paths" => "^/\\.well-known/"],
    ],])
    .unwrap();
    assert_same(
        php_array!["^/\\.well-known/"],
        &at(&config, &["profiler", "excluded_paths"]),
    );
}

#[rstest]
#[case::zero(0, "only accepts HTTP status codes between 100 and 599, \"0\" given")]
#[case::below_the_lower_bound(
    99,
    "only accepts HTTP status codes between 100 and 599, \"99\" given"
)]
#[case::above_the_upper_bound(
    600,
    "only accepts HTTP status codes between 100 and 599, \"600\" given"
)]
#[case::negative(-1, "only accepts HTTP status codes between 100 and 599, \"-1\" given")]
fn testProfilerExcludedHttpCodesRejectsCodesOutOfRange(#[case] code: i64, #[case] message: &str) {
    assert_invalid(
        process(php_array![
            php_array!["profiler" => php_array!["excluded_http_codes" => php_array![code]]]
        ]),
        message,
    );
}

#[test]
fn testProfilerExcludedPathsRejectsEmptyPatterns() {
    assert_invalid(
        process(php_array![php_array![
            "profiler" => php_array!["excluded_paths" => php_array![""]],
        ],]),
        "",
    );
}

#[test]
fn testProfilerExcludedHttpCodesRejectsEmptyPathPatterns() {
    assert_invalid(
        process(php_array![php_array![
            "profiler" => php_array!["excluded_http_codes" => php_array![404 => php_array![""]]],
        ],]),
        "",
    );
}

#[test]
fn testProfilerExcludedPathsRejectsInvalidRegularExpressions() {
    assert_invalid(
        process(php_array![php_array![
            "profiler" => php_array!["excluded_paths" => php_array!["^/foo("]],
        ],]),
        "Invalid regular expression in the \"excluded_paths\" option",
    );
}

#[test]
fn testProfilerExcludedHttpCodesRejectsInvalidRegularExpressions() {
    assert_invalid(
        process(php_array![php_array![
            "profiler" => php_array![
                "excluded_http_codes" => php_array![404 => php_array!["^/foo("]],
            ],
        ],]),
        "Invalid regular expression in the \"excluded_http_codes\" option",
    );
}

#[test]
fn testUriSignerSecretAcceptsASingleSecret() {
    let config = process(php_array![
        php_array!["uri_signer" => php_array!["secret" => "s3cr3t"]],
    ])
    .unwrap();
    assert_same(
        php_array!["s3cr3t"],
        &at(&config, &["uri_signer", "secret"]),
    );
}

#[test]
fn testUriSignerSecretIsOverriddenAcrossFiles() {
    let config = process(php_array![
        php_array!["uri_signer" => php_array!["secret" => "old"]],
        php_array![
            "uri_signer" => php_array!["secret" => php_array!["new", "old"]],
        ],
    ])
    .unwrap();
    assert_same(
        php_array!["new", "old"],
        &at(&config, &["uri_signer", "secret"]),
    );
}

#[test]
fn testInvalidSessionName() {
    for session_name in ["a.b", "a[", "a[]", "a[b]", "a=b", "a+b"] {
        assert_invalid(
            process(php_array![php_array![
                "session" => php_array![
                    "name" => session_name,
                    "cookie_secure" => "auto",
                    "cookie_samesite" => "lax",
                ],
            ]]),
            "",
        );
    }
}

#[test]
fn testFormCsrfProtectionFieldAttrDoNotNormalizeKeys() {
    let config = process(php_array![
        php_array![
            "form" => php_array![
                "csrf_protection" => php_array!["field_attr" => php_array!["data-example-attr" => "value"]],
            ],
        ],
    ]).unwrap();
    assert_same(
        php_array!["data-example-attr" => "value"],
        &at(&config, &["form", "csrf_protection", "field_attr"]),
    );
}

#[test]
fn testRequestFormatNamesWithDashesAreNotNormalized() {
    let config = process(php_array![php_array![
        "request" => php_array![
            "formats" => php_array!["my-format" => "application/x-my-format"],
        ],
    ],])
    .unwrap();
    let formats = at(&config, &["request", "formats"]);
    assert_eq!(
        vec![Key::from("my-format")],
        formats
            .as_array()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    );
}

#[test]
fn testInvalidHttpMethodOverride() {
    for method in ["CONNECT", "GET", "HEAD", "TRACE"] {
        assert_invalid(
            process(php_array![
                php_array!["allowed_http_method_override" => php_array![method]]
            ]),
            "The HTTP methods \"GET\", \"HEAD\", \"CONNECT\", and \"TRACE\" cannot be overridden.",
        );
    }
}

#[test]
fn testRemoteEventCanBeConfigured() {
    for key in ["remote_event", "remote-event"] {
        for enabled in [true, false] {
            let config = process(php_array![php_array![
                "http_method_override" => false,
                "handle_all_throwables" => true,
                "php_errors" => php_array!["log" => true],
                key => php_array!["enabled" => enabled],
            ]])
            .unwrap();
            assert_same(
                php_array!["enabled" => enabled],
                &at(&config, &["remote_event"]),
            );
        }
    }
}

fn get_bundle_default_config() -> PhpArray {
    php_array![
        "http_method_override" => false,
        "allowed_http_method_override" => Value::Null,
        "handle_all_throwables" => true,
        "trust_x_sendfile_type_header" => "%env(bool:default::SYMFONY_TRUST_X_SENDFILE_TYPE_HEADER)%",
        "ide" => Value::Null,
        "default_locale" => "en",
        "enabled_locales" => PhpArray::new(),
        "set_locale_from_accept_language" => false,
        "set_content_language_from_locale" => false,
        "secret" => "s3cr3t",
        "trusted_hosts" => php_array!["%env(default::SYMFONY_TRUSTED_HOSTS)%"],
        "trusted_proxies" => php_array!["%env(default::SYMFONY_TRUSTED_PROXIES)%"],
        "trusted_headers" => php_array!["%env(default::SYMFONY_TRUSTED_HEADERS)%"],
        "csrf_protection" => php_array![
            "enabled" => Value::Null,
            "cookie_name" => "csrf-token",
            "check_header" => false,
            "stateless_token_ids" => PhpArray::new(),
        ],
        "form" => php_array![
            "enabled" => true,
            "csrf_protection" => php_array![
                "enabled" => Value::Null,
                "field_name" => "_token",
                "field_attr" => php_array!["data-controller" => "csrf-protection"],
                "token_id" => Value::Null,
            ],
        ],
        "esi" => php_array!["enabled" => false],
        "ssi" => php_array!["enabled" => false],
        "fragments" => php_array![
            "enabled" => false,
            "path" => "/_fragment",
            "hinclude_default_template" => Value::Null,
        ],
        "uri_signer" => php_array!["secret" => PhpArray::new(), "expiration" => Value::Null],
        "profiler" => php_array![
            "enabled" => false,
            "only_exceptions" => false,
            "only_main_requests" => false,
            "excluded_paths" => PhpArray::new(),
            "excluded_http_codes" => PhpArray::new(),
            "dsn" => "file:%kernel.cache_dir%/profiler",
            "collect" => true,
            "collect_parameter" => Value::Null,
            "collect_serializer_data" => true,
        ],
        "session" => php_array![
            "enabled" => false,
            "storage_factory_id" => Value::Null,
            "cookie_httponly" => true,
            "cookie_samesite" => "lax",
            "cookie_secure" => "auto",
            "metadata_update_threshold" => 0,
            "isolate_attributes" => false,
        ],
        "request" => php_array![
            "enabled" => false,
            "formats" => PhpArray::new(),
            "serializer" => Value::Null,
        ],
        "response" => php_array!["serializer" => Value::Null],
        "php_errors" => php_array!["log" => true, "throw" => Value::Null],
        "disallow_search_engine_index" => Value::Null,
        "error_controller" => "error_controller",
        "secrets" => php_array![
            "enabled" => true,
            "vault_directory" => "%kernel.project_dir%/config/secrets/%kernel.runtime_environment%",
            "local_dotenv_file" => "%kernel.project_dir%/.env.%kernel.environment%.local",
            "decryption_env_var" => "base64:default::SYMFONY_DECRYPTION_SECRET",
        ],
        "http_cache" => php_array![
            "enabled" => false,
            "debug" => "%kernel.debug%",
            "private_headers" => PhpArray::new(),
            "skip_response_headers" => PhpArray::new(),
        ],
        "exceptions" => PhpArray::new(),
    ]
}

/// `expectUserDeprecationMessage($message)`.
fn assert_deprecated(message: &str, seen: &[symfony_deprecation_contracts::Deprecation]) {
    assert!(
        seen.iter().any(|d| d.message == message.as_bytes()),
        "{seen:?}"
    );
}

#[test]
fn testTerminateOnCacheHitDeprecation() {
    let (result, seen) = symfony_deprecation_contracts::collect(|| {
        process(php_array![php_array![
            "http_cache" => php_array!["terminate_on_cache_hit" => true],
        ],])
    });
    result.unwrap();
    assert_deprecated(
        "Since symfony/framework-bundle 8.1: Setting the \"framework.http_cache.terminate_on_cache_hit\" configuration option is deprecated. It will be removed in version 9.0.",
        &seen,
    );
}

#[test]
fn testDebugArgumentDeprecation() {
    let (_, seen) =
        symfony_deprecation_contracts::collect(|| Configuration::new(Some(true), classes()));
    assert_deprecated(
        "Since symfony/framework-bundle 8.2: Passing \"$debug\" to \"Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Configuration::__construct()\" is deprecated, the argument will be removed in 9.0.",
        &seen,
    );
}

#[test]
fn testIdeDeprecation() {
    let (result, seen) = symfony_deprecation_contracts::collect(|| {
        process(php_array![php_array!["ide" => "phpstorm"]])
    });
    result.unwrap();
    assert_deprecated(
        "Since symfony/framework-bundle 8.2: Setting the \"framework.ide\" configuration option is deprecated, use the \"SYMFONY_IDE\" env var instead.",
        &seen,
    );
}

#[test]
fn testHincludeDefaultTemplateDeprecation() {
    let (result, seen) = symfony_deprecation_contracts::collect(|| {
        process(php_array![php_array![
            "fragments" => php_array!["hinclude_default_template" => "default.html.twig"],
        ],])
    });
    result.unwrap();
    assert_deprecated(
        "Since symfony/framework-bundle 8.2: Setting the \"framework.fragments.hinclude_default_template\" configuration option is deprecated. It will be removed in version 9.0.",
        &seen,
    );
}
