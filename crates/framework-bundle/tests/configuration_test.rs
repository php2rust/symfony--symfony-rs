//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\ConfigurationTest.php.
//!
//! The class registry is `FrameworkBundle`'s test environment: every
//! component its `require-dev` installs, `seld/jsonlint` among them, and
//! not `FullStack` nor Doctrine DBAL. The platform has the openssl
//! extension (`#[RequiresPhpExtension('openssl')]`) except where a test
//! asks for it to be missing, which upstream skips when openssl is
//! loaded.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/ConfigurationTest.php

use std::sync::Arc;

use php_value::object::EnumCase;
use php_value::vectors::phpunit_equals;
use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::{Error, Processor};
use symfony_dependency_injection::class_metadata::{ClassKind, ClassMetadata, ClassRegistry};
use symfony_framework_bundle::dependency_injection::{Configuration, Platform};

/// `self::class`, a class `supports` accepts.
const SELF_CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\ConfigurationTest";
const PLACES: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\Fixtures\\Workflow\\Places";
const COMPRESSOR_INTERFACE: &str =
    "Symfony\\Component\\AssetMapper\\Compressor\\CompressorInterface";
/// `JsonDecode::DETAILED_ERROR_MESSAGES`.
const DETAILED_ERROR_MESSAGES: &str = "json_decode_detailed_errors";

/// `CompressorInterface::DEFAULT_EXTENSIONS`.
fn default_extensions() -> PhpArray {
    PhpArray::list(
        [
            "css", "cur", "eot", "html", "js", "json", "md", "otc", "otf", "proto", "rss", "rtf",
            "svg", "ttc", "ttf", "txt", "wasm", "xml",
        ]
        .map(Value::from),
    )
}

/// The classes of `FrameworkBundle`'s test environment.
fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    for class in [
        "Symfony\\Component\\Asset\\Package",
        "Symfony\\Component\\AssetMapper\\AssetMapper",
        "Symfony\\Component\\Form\\Form",
        "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizer",
        "Symfony\\Component\\HttpClient\\HttpClient",
        "Symfony\\Component\\JsonStreamer\\JsonStreamWriter",
        "Symfony\\Component\\Lock\\Lock",
        "Symfony\\Component\\Mailer\\Mailer",
        "Symfony\\Component\\Notifier\\Notifier",
        "Symfony\\Component\\PropertyAccess\\PropertyAccessor",
        "Symfony\\Component\\RateLimiter\\Policy\\TokenBucketLimiter",
        "Symfony\\Component\\RemoteEvent\\RemoteEvent",
        "Symfony\\Component\\Scheduler\\Schedule",
        "Symfony\\Component\\Scheduler\\Messenger\\SchedulerTransportFactory",
        "Symfony\\Component\\Semaphore\\Semaphore",
        "Symfony\\Component\\Serializer\\Serializer",
        "Seld\\JsonLint\\JsonParser",
        "Symfony\\Component\\Translation\\Translator",
        "Symfony\\Component\\TypeInfo\\Type",
        "Symfony\\Component\\Uid\\Factory\\UuidFactory",
        "Symfony\\Component\\Validator\\Validation",
        "Symfony\\Component\\Webhook\\Controller\\WebhookController",
        "Symfony\\Component\\WebLink\\HttpHeaderSerializer",
        "Symfony\\Component\\Workflow\\WorkflowEvents",
        SELF_CLASS,
        "stdClass",
    ] {
        registry.add_class(ClassMetadata::class(class));
    }
    for interface in [
        "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerInterface",
        "Symfony\\Component\\JsonStreamer\\StreamWriterInterface",
        "Symfony\\Component\\Messenger\\MessageBusInterface",
        "Symfony\\Component\\PropertyInfo\\PropertyInfoExtractorInterface",
    ] {
        registry.add_class(ClassMetadata::interface(interface));
    }
    registry.add_class(
        ClassMetadata::interface(COMPRESSOR_INTERFACE)
            .with_constant("DEFAULT_EXTENSIONS", Value::Array(default_extensions())),
    );
    let mut places = ClassMetadata::class(PLACES);
    places.kind = ClassKind::Enum;
    registry.add_class(places);
    Arc::new(registry)
}

/// The `OPENSSL_CIPHER_*` constants.
const OPENSSL_CIPHER_RC2_40: i64 = 0;
const OPENSSL_CIPHER_AES_256_CBC: i64 = 7;

fn openssl() -> Platform {
    Platform {
        openssl_ciphers: [
            ("RC2_40", 0),
            ("RC2_128", 1),
            ("RC2_64", 2),
            ("DES", 3),
            ("3DES", 4),
            ("AES_128_CBC", 5),
            ("AES_192_CBC", 6),
            ("AES_256_CBC", 7),
        ]
        .into_iter()
        .map(|(name, value)| (format!("OPENSSL_CIPHER_{name}"), value))
        .collect(),
        ..Platform::default()
    }
}

/// `new Configuration($debug)`.
fn configuration(debug: bool) -> Configuration {
    symfony_config::composer::set_installed_versions([(
        "symfony/framework-bundle",
        Some("8.1.11.0"),
    )]);
    Configuration::new(debug, classes(), openssl())
}

/// `(new Processor())->processConfiguration(new Configuration($debug), $configs)`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the configs are built in the call, as upstream does"
)]
fn process(debug: bool, configs: PhpArray) -> Result<PhpArray, Error> {
    Processor::new().process_configuration(&configuration(debug), &configs)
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
    let config = process(
        true,
        php_array![php_array![
            "secret" => "s3cr3t",
            "serializer" => php_array!["default_context" => php_array!["foo" => "bar"]],
        ]],
    )
    .unwrap();
    assert_equals(get_bundle_default_config(), &Value::Array(config));
}

#[test]
fn testInvalidSessionName() {
    for session_name in ["a.b", "a[", "a[]", "a[b]", "a=b", "a+b"] {
        assert_invalid(
            process(
                true,
                php_array![php_array![
                    "session" => php_array![
                        "name" => session_name,
                        "cookie_secure" => "auto",
                        "cookie_samesite" => "lax",
                    ],
                ]],
            ),
            "",
        );
    }
}

#[test]
fn testAssetsCanBeEnabled() {
    let config = process(true, php_array![php_array!["assets" => Value::Null]]).unwrap();
    let default_config = php_array![
        "enabled" => true,
        "version_strategy" => Value::Null,
        "version" => Value::Null,
        "version_format" => "%%s?%%s",
        "base_path" => "",
        "base_urls" => php_array![],
        "packages" => php_array![],
        "json_manifest_path" => Value::Null,
        "strict_mode" => false,
    ];
    assert_equals(default_config, &at(&config, &["assets"]));
}

#[test]
fn testAssetMapperCanBeEnabled() {
    let config = process(true, php_array![php_array!["asset_mapper" => Value::Null]]).unwrap();
    let default_config = php_array![
        "enabled" => true,
        "paths" => php_array![],
        "excluded_patterns" => php_array![],
        "server" => true,
        "public_prefix" => "/assets/",
        "missing_import_mode" => "warn",
        "extensions" => php_array![],
        "importmap_path" => "%kernel.project_dir%/importmap.php",
        "importmap_polyfill" => "es-module-shims",
        "vendor_dir" => "%kernel.project_dir%/assets/vendor",
        "importmap_script_attributes" => php_array![],
        "exclude_dotfiles" => true,
        "precompress" => php_array![
            "enabled" => false,
            "formats" => php_array![],
            "extensions" => default_extensions(),
        ],
    ];
    assert_equals(default_config, &at(&config, &["asset_mapper"]));
}

#[test]
fn testAssetMapperPolyfillValue() {
    let cases: [(Value, bool, Value); 5] = [
        (
            Value::Bool(true),
            false,
            Value::from("Must be either an importmap name or false."),
        ),
        (Value::Null, true, Value::from("es-module-shims")),
        (
            Value::from("es-module-shims"),
            true,
            Value::from("es-module-shims"),
        ),
        (Value::from("foo"), true, Value::from("foo")),
        (Value::Bool(false), true, Value::Bool(false)),
    ];
    for (polyfill_value, is_valid, expected) in cases {
        let asset_mapper = if polyfill_value.is_null() {
            php_array![]
        } else {
            php_array!["importmap_polyfill" => polyfill_value]
        };
        let result = process(true, php_array![php_array!["asset_mapper" => asset_mapper]]);
        if is_valid {
            assert_equals(
                expected,
                &at(&result.unwrap(), &["asset_mapper", "importmap_polyfill"]),
            );
        } else {
            let message = expected.as_string().unwrap().to_string_lossy().into_owned();
            assert_invalid(result, &message);
        }
    }
}

#[test]
fn testValidAssetsPackageNameConfiguration() {
    for package_name in ["foobar", "foo-bar", "foo_bar"] {
        let config = process(
            true,
            php_array![php_array![
                "assets" => php_array!["packages" => php_array![package_name => php_array![]]],
            ]],
        )
        .unwrap();
        let packages = at(&config, &["assets", "packages"]);
        assert!(
            packages
                .as_array()
                .unwrap()
                .contains_key(&Key::from(package_name)),
            "{package_name}"
        );
    }
}

#[test]
fn testInvalidAssetsConfiguration() {
    // helper to turn config into embedded package config
    let create_package_config = |package_config: PhpArray| {
        php_array![
            "base_urls" => "//example.com",
            "version" => 1,
            "packages" => php_array!["foo" => package_config],
        ]
    };
    let configs = [
        (
            php_array!["version" => 1, "version_strategy" => "foo"],
            "\"version_strategy\" and \"version\"",
        ),
        (
            php_array!["json_manifest_path" => "/foo.json", "version_strategy" => "foo"],
            "\"version_strategy\" and \"json_manifest_path\"",
        ),
        (
            php_array!["json_manifest_path" => "/foo.json", "version" => "1"],
            "\"version\" and \"json_manifest_path\"",
        ),
    ];
    for (config, both) in configs {
        assert_invalid(
            process(true, php_array![php_array!["assets" => config.clone()]]),
            &format!("You cannot use both {both} at the same time under \"assets\"."),
        );
        assert_invalid(
            process(
                true,
                php_array![php_array!["assets" => create_package_config(config)]],
            ),
            &format!("You cannot use both {both} at the same time under \"assets\" packages."),
        );
    }
}

/// `['enabled' => $enabled, 'resources' => $resources]`.
fn lock(enabled: bool, resources: PhpArray) -> PhpArray {
    php_array!["enabled" => enabled, "resources" => resources]
}

/// `['name' => $name, 'value' => $value]`.
fn named(name: &str, value: &str) -> PhpArray {
    php_array!["name" => name, "value" => value]
}

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's data provider")]
fn testValidLockConfiguration() {
    let fs = || php_array!["flock"];
    let fs_sem = || php_array!["flock", "semaphore"];
    let foo_bar = || php_array!["foo" => php_array!["flock"], "bar" => php_array!["semaphore"]];
    let foo_sem_bar = || php_array!["foo" => fs_sem(), "bar" => php_array!["semaphore"]];
    let default = |r: PhpArray| php_array!["default" => r];
    let cases: Vec<(Value, PhpArray)> = vec![
        // SemaphoreStore::isSupported() is false: no sysvsem.
        (Value::Null, lock(true, default(fs()))),
        (Value::from("flock"), lock(true, default(fs()))),
        (Value::from(fs_sem()), lock(true, default(fs_sem()))),
        (
            Value::from(php_array!["foo" => "flock", "bar" => "semaphore"]),
            lock(true, foo_bar()),
        ),
        (
            Value::from(php_array!["foo" => fs_sem(), "bar" => "semaphore"]),
            lock(true, foo_sem_bar()),
        ),
        (
            Value::from(php_array!["default" => "flock"]),
            lock(true, default(fs())),
        ),
        (
            Value::from(php_array!["enabled" => false, 0 => "flock"]),
            lock(false, default(fs())),
        ),
        (
            Value::from(php_array!["enabled" => false, 0 => fs_sem()]),
            lock(false, default(fs_sem())),
        ),
        (
            Value::from(php_array!["enabled" => false, "foo" => "flock", "bar" => "semaphore"]),
            lock(false, foo_bar()),
        ),
        (
            Value::from(php_array!["enabled" => false, "foo" => fs_sem()]),
            lock(false, php_array!["foo" => fs_sem()]),
        ),
        (
            Value::from(php_array!["enabled" => false, "default" => "flock"]),
            lock(false, default(fs())),
        ),
        (
            Value::from(php_array!["resources" => "flock"]),
            lock(true, default(fs())),
        ),
        (
            Value::from(php_array!["resources" => fs_sem()]),
            lock(true, default(fs_sem())),
        ),
        (
            Value::from(
                php_array!["resources" => php_array!["foo" => "flock", "bar" => "semaphore"]],
            ),
            lock(true, foo_bar()),
        ),
        (
            Value::from(
                php_array!["resources" => php_array!["foo" => fs_sem(), "bar" => "semaphore"]],
            ),
            lock(true, foo_sem_bar()),
        ),
        (
            Value::from(php_array!["resources" => php_array!["default" => "flock"]]),
            lock(true, default(fs())),
        ),
        (
            Value::from(php_array!["enabled" => false, "resources" => "flock"]),
            lock(false, default(fs())),
        ),
        (
            Value::from(php_array!["enabled" => false, "resources" => fs_sem()]),
            lock(false, default(fs_sem())),
        ),
        (
            Value::from(php_array![
                "enabled" => false,
                "resources" => php_array!["foo" => "flock", "bar" => "semaphore"],
            ]),
            lock(false, foo_bar()),
        ),
        (
            Value::from(php_array![
                "enabled" => false,
                "resources" => php_array!["foo" => fs_sem(), "bar" => "semaphore"],
            ]),
            lock(false, foo_sem_bar()),
        ),
        (
            Value::from(
                php_array!["enabled" => false, "resources" => php_array!["default" => "flock"]],
            ),
            lock(false, default(fs())),
        ),
        // xml
        (
            Value::from(php_array!["resource" => fs()]),
            lock(true, default(fs())),
        ),
        (
            Value::from(php_array!["resource" => php_array!["flock", named("foo", "semaphore")]]),
            lock(
                true,
                php_array!["default" => fs(), "foo" => php_array!["semaphore"]],
            ),
        ),
        (
            Value::from(php_array!["resource" => php_array![named("foo", "flock")]]),
            lock(true, php_array!["foo" => fs()]),
        ),
        (
            Value::from(php_array![
                "resource" => php_array![named("foo", "flock"), named("foo", "semaphore")],
            ]),
            lock(true, php_array!["foo" => fs_sem()]),
        ),
        (
            Value::from(php_array![
                "resource" => php_array![named("foo", "flock"), named("bar", "semaphore")],
            ]),
            lock(true, foo_bar()),
        ),
        (
            Value::from(php_array![
                "resource" => php_array![
                    named("foo", "flock"),
                    named("foo", "semaphore"),
                    named("bar", "semaphore"),
                ],
            ]),
            lock(true, foo_sem_bar()),
        ),
        (
            Value::from(php_array!["enabled" => false, "resource" => fs()]),
            lock(false, default(fs())),
        ),
        (
            Value::from(php_array![
                "enabled" => false,
                "resource" => php_array!["flock", named("foo", "semaphore")],
            ]),
            lock(
                false,
                php_array!["default" => fs(), "foo" => php_array!["semaphore"]],
            ),
        ),
        (
            Value::from(
                php_array!["enabled" => false, "resource" => php_array![named("foo", "flock")]],
            ),
            lock(false, php_array!["foo" => fs()]),
        ),
        (
            Value::from(php_array![
                "enabled" => false,
                "resource" => php_array![named("foo", "flock"), named("foo", "semaphore")],
            ]),
            lock(false, php_array!["foo" => fs_sem()]),
        ),
        (
            Value::from(php_array![
                "enabled" => false,
                "resource" => php_array![named("foo", "flock"), named("bar", "semaphore")],
            ]),
            lock(false, foo_bar()),
        ),
        (
            Value::from(php_array![
                "enabled" => false,
                "resource" => php_array![
                    named("foo", "flock"),
                    named("foo", "semaphore"),
                    named("bar", "semaphore"),
                ],
            ]),
            lock(false, foo_sem_bar()),
        ),
    ];
    for (lock_config, processed_config) in cases {
        let config = process(true, php_array![php_array!["lock" => lock_config.clone()]])
            .unwrap_or_else(|e| panic!("{lock_config:?}: {e:?}"));
        assert!(config.contains_key(&Key::from("lock")));
        assert_equals(processed_config, &at(&config, &["lock"]));
    }
}

#[test]
fn testLockMergeConfigs() {
    let config = process(
        true,
        php_array![
            php_array!["lock" => php_array!["payload" => "flock"]],
            php_array!["lock" => php_array!["payload" => "semaphore"]],
        ],
    )
    .unwrap();
    assert_equals(
        php_array![
            "enabled" => true,
            "resources" => php_array!["payload" => php_array!["semaphore"]],
        ],
        &at(&config, &["lock"]),
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's data provider")]
fn testValidSemaphoreConfiguration() {
    let semaphore = |enabled: bool, resources: PhpArray| php_array!["enabled" => enabled, "resources" => resources];
    let default = || php_array!["default" => "redis://default"];
    let foo_bar = || php_array!["foo" => "redis://foo", "bar" => "redis://bar"];
    let cases: Vec<(Value, PhpArray)> = vec![
        (Value::Null, semaphore(true, php_array![])),
        (Value::from("redis://default"), semaphore(true, default())),
        (Value::from(foo_bar()), semaphore(true, foo_bar())),
        (Value::from(default()), semaphore(true, default())),
        (
            Value::from(php_array!["enabled" => false, 0 => "redis://default"]),
            semaphore(false, default()),
        ),
        (
            Value::from(
                php_array!["enabled" => false, "foo" => "redis://foo", "bar" => "redis://bar"],
            ),
            semaphore(false, foo_bar()),
        ),
        (
            Value::from(php_array!["enabled" => false, "default" => "redis://default"]),
            semaphore(false, default()),
        ),
        (
            Value::from(php_array!["resources" => "redis://default"]),
            semaphore(true, default()),
        ),
        (
            Value::from(php_array!["resources" => foo_bar()]),
            semaphore(true, foo_bar()),
        ),
        (
            Value::from(php_array!["resources" => default()]),
            semaphore(true, default()),
        ),
        (
            Value::from(php_array!["enabled" => false, "resources" => "redis://default"]),
            semaphore(false, default()),
        ),
        (
            Value::from(php_array!["enabled" => false, "resources" => foo_bar()]),
            semaphore(false, foo_bar()),
        ),
        (
            Value::from(php_array!["enabled" => false, "resources" => default()]),
            semaphore(false, default()),
        ),
        // xml
        (
            Value::from(php_array!["resource" => php_array!["redis://default"]]),
            semaphore(true, default()),
        ),
        (
            Value::from(php_array![
                "resource" => php_array!["redis://default", named("foo", "redis://default")],
            ]),
            semaphore(
                true,
                php_array!["default" => "redis://default", "foo" => "redis://default"],
            ),
        ),
        (
            Value::from(php_array!["resource" => php_array![named("foo", "redis://default")]]),
            semaphore(true, php_array!["foo" => "redis://default"]),
        ),
        (
            Value::from(php_array![
                "resource" => php_array![
                    named("foo", "redis://default"),
                    named("bar", "redis://default"),
                ],
            ]),
            semaphore(
                true,
                php_array!["foo" => "redis://default", "bar" => "redis://default"],
            ),
        ),
        (
            Value::from(
                php_array!["enabled" => false, "resource" => php_array!["redis://default"]],
            ),
            semaphore(false, default()),
        ),
        (
            Value::from(php_array![
                "enabled" => false,
                "resource" => php_array!["redis://default", named("foo", "redis://default")],
            ]),
            semaphore(
                false,
                php_array!["default" => "redis://default", "foo" => "redis://default"],
            ),
        ),
        (
            Value::from(php_array![
                "enabled" => false,
                "resource" => php_array![named("foo", "redis://default")],
            ]),
            semaphore(false, php_array!["foo" => "redis://default"]),
        ),
        (
            Value::from(php_array![
                "enabled" => false,
                "resource" => php_array![named("foo", "redis://foo"), named("bar", "redis://bar")],
            ]),
            semaphore(false, foo_bar()),
        ),
    ];
    for (semaphore_config, processed_config) in cases {
        let config = process(
            true,
            php_array![php_array!["semaphore" => semaphore_config.clone()]],
        )
        .unwrap_or_else(|e| panic!("{semaphore_config:?}: {e:?}"));
        assert!(config.contains_key(&Key::from("semaphore")));
        assert_equals(processed_config, &at(&config, &["semaphore"]));
    }
}

#[test]
fn testItShowANiceMessageIfTwoMessengerBusesAreConfiguredButNoDefaultBus() {
    assert_invalid(
        process(
            true,
            php_array![
                "framework" => php_array![
                    "messenger" => php_array![
                        "default_bus" => Value::Null,
                        "buses" => php_array![
                            "first_bus" => php_array![],
                            "second_bus" => php_array![],
                        ],
                    ],
                ],
            ],
        ),
        "You must specify the \"default_bus\" if you define more than one bus.",
    );
}

#[test]
fn testBusMiddlewareDontMerge() {
    let config = process(
        true,
        php_array![
            php_array![
                "messenger" => php_array![
                    "default_bus" => "existing_bus",
                    "buses" => php_array![
                        "existing_bus" => php_array!["middleware" => "existing_bus.middleware"],
                        "common_bus" => php_array![
                            "default_middleware" => false,
                            "middleware" => "common_bus.old_middleware",
                        ],
                    ],
                ],
            ],
            php_array![
                "messenger" => php_array![
                    "buses" => php_array![
                        "common_bus" => php_array!["middleware" => "common_bus.new_middleware"],
                        "new_bus" => php_array!["middleware" => "new_bus.middleware"],
                    ],
                ],
            ],
        ],
    )
    .unwrap();
    let default_middleware = |enabled: bool| php_array!["enabled" => enabled, "allow_no_handlers" => false, "allow_no_senders" => true];
    let middleware = |id: &str| php_array![php_array!["id" => id, "arguments" => php_array![]]];
    assert_equals(
        php_array![
            "existing_bus" => php_array![
                "default_middleware" => default_middleware(true),
                "middleware" => middleware("existing_bus.middleware"),
            ],
            "common_bus" => php_array![
                "default_middleware" => default_middleware(false),
                "middleware" => middleware("common_bus.new_middleware"),
            ],
            "new_bus" => php_array![
                "default_middleware" => default_middleware(true),
                "middleware" => middleware("new_bus.middleware"),
            ],
        ],
        &at(&config, &["messenger", "buses"]),
    );
}

#[test]
fn testItErrorsWhenDefaultBusDoesNotExist() {
    assert_invalid(
        process(
            true,
            php_array![php_array![
                "messenger" => php_array![
                    "default_bus" => "foo",
                    "buses" => php_array!["bar" => Value::Null, "baz" => Value::Null],
                ],
            ]],
        ),
        "The specified default bus \"foo\" is not configured. Available buses are \"bar\", \"baz\".",
    );
}

#[test]
fn testLockCanBeDisabled() {
    let config = process(
        true,
        php_array![php_array!["lock" => php_array!["enabled" => false]]],
    )
    .unwrap();
    assert_same(false, &at(&config, &["lock", "enabled"]));
}

#[test]
fn testEnabledLockNeedsResources() {
    assert_invalid(
        process(
            true,
            php_array![php_array!["lock" => php_array!["enabled" => true]]],
        ),
        "Invalid configuration for path \"framework.lock\": At least one resource must be defined.",
    );
}

/// `['http_method_override' => false, 'handle_all_throwables' => true,
/// 'php_errors' => ['log' => true]] + $config`.
fn base(key: &str, value: impl Into<Value>) -> PhpArray {
    php_array![
        "http_method_override" => false,
        "handle_all_throwables" => true,
        "php_errors" => php_array!["log" => true],
        key => value.into(),
    ]
}

#[test]
fn testWorkflowNamedWorkflowsCanSetAnyOption() {
    let config = process(
        true,
        php_array![base(
            "workflows",
            php_array![
                "workflows" => php_array![
                    "type" => "workflow",
                    "supports" => php_array![SELF_CLASS],
                    "places" => php_array!["draft", "published"],
                    "transitions" => php_array![php_array![
                        "name" => "publish",
                        "from" => "draft",
                        "to" => "published",
                    ]],
                    "events_to_dispatch" => php_array![],
                    "metadata" => php_array!["title" => "Workflows"],
                ],
            ],
        )],
    )
    .unwrap();
    let workflows = at(&config, &["workflows", "workflows"]);
    let keys: Vec<Value> = workflows
        .as_array()
        .unwrap()
        .keys()
        .map(Key::to_value)
        .collect();
    assert_eq!(keys, [Value::from("workflows")]);
    assert_same(
        php_array!["title" => "Workflows"],
        &at(
            &config,
            &["workflows", "workflows", "workflows", "metadata"],
        ),
    );
}

#[test]
fn testWorkflowMustBeAnArray() {
    assert_invalid(
        process(
            true,
            php_array![base("workflows", php_array!["blog" => "foo"])],
        ),
        "Invalid type for path \"framework.workflows.workflows.blog\". Expected \"array\", but got \"string\"",
    );
}

fn default_context(config: &PhpArray) -> Value {
    at(config, &["serializer"])
        .as_array()
        .and_then(|s| s.get(&Key::from("default_context")))
        .cloned()
        .unwrap_or_else(|| Value::Array(PhpArray::new()))
}

#[test]
fn testSerializerJsonDetailedErrorMessagesEnabledWhenDefaultContextIsConfigured() {
    let config = process(
        true,
        php_array![php_array![
            "serializer" => php_array!["default_context" => php_array!["foo" => "bar"]],
        ]],
    )
    .unwrap();
    assert_same(
        php_array!["foo" => "bar", DETAILED_ERROR_MESSAGES => true],
        &default_context(&config),
    );
}

#[test]
fn testSerializerJsonDetailedErrorMessagesInDefaultContextCanBeDisabled() {
    let config = process(
        true,
        php_array![php_array![
            "serializer" => php_array![
                "default_context" => php_array!["foo" => "bar", DETAILED_ERROR_MESSAGES => false],
            ],
        ]],
    )
    .unwrap();
    assert_same(
        php_array!["foo" => "bar", DETAILED_ERROR_MESSAGES => false],
        &default_context(&config),
    );
}

#[test]
fn testSerializerJsonDetailedErrorMessagesInDefaultContextCanBeDisabledWithSeveralConfigsBeingMerged()
 {
    let config = process(
        true,
        php_array![
            php_array![
                "serializer" => php_array![
                    "default_context" => php_array!["foo" => "bar", DETAILED_ERROR_MESSAGES => false],
                ],
            ],
            php_array![
                "serializer" => php_array!["default_context" => php_array!["foobar" => "baz"]],
            ],
        ],
    )
    .unwrap();
    assert_same(
        php_array!["foo" => "bar", DETAILED_ERROR_MESSAGES => false, "foobar" => "baz"],
        &default_context(&config),
    );
}

#[test]
fn testScopedHttpClientsInheritRateLimiterAndRetryFailedConfiguration() {
    let client = || php_array!["base_uri" => "http://example.com"];
    let mut bar = client();
    bar.insert("rate_limiter", Value::Bool(true));
    bar.insert("retry_failed", Value::Bool(true));
    let mut baz = client();
    baz.insert("rate_limiter", Value::Bool(false));
    baz.insert("retry_failed", Value::Bool(false));
    let mut qux = client();
    qux.insert("rate_limiter", Value::from("foo_limiter"));
    qux.insert(
        "retry_failed",
        Value::from(php_array!["max_retries" => 88, "delay" => 999]),
    );
    let config = process(
        true,
        php_array![php_array![
            "http_client" => php_array![
                "default_options" => php_array![
                    "rate_limiter" => "default_limiter",
                    "retry_failed" => php_array!["max_retries" => 77],
                ],
                "scoped_clients" => php_array![
                    "foo" => client(),
                    "bar" => bar,
                    "baz" => baz,
                    "qux" => qux,
                ],
            ],
        ]],
    )
    .unwrap();
    let scoped = |client: &str, path: &[&str]| {
        let mut full = vec!["http_client", "scoped_clients", client];
        full.extend_from_slice(path);
        at(&config, &full)
    };

    assert_same("default_limiter", &scoped("foo", &["rate_limiter"]));
    assert_same(true, &scoped("foo", &["retry_failed", "enabled"]));
    assert_same(77, &scoped("foo", &["retry_failed", "max_retries"]));
    assert_same(1000, &scoped("foo", &["retry_failed", "delay"]));

    assert_same("default_limiter", &scoped("bar", &["rate_limiter"]));
    assert_same(true, &scoped("bar", &["retry_failed", "enabled"]));
    assert_same(77, &scoped("bar", &["retry_failed", "max_retries"]));
    assert_same(1000, &scoped("bar", &["retry_failed", "delay"]));

    assert_same(Value::Null, &scoped("baz", &["rate_limiter"]));
    assert_same(false, &scoped("baz", &["retry_failed", "enabled"]));
    assert_same(3, &scoped("baz", &["retry_failed", "max_retries"]));
    assert_same(1000, &scoped("baz", &["retry_failed", "delay"]));

    assert_same("foo_limiter", &scoped("qux", &["rate_limiter"]));
    assert_same(true, &scoped("qux", &["retry_failed", "enabled"]));
    assert_same(88, &scoped("qux", &["retry_failed", "max_retries"]));
    assert_same(999, &scoped("qux", &["retry_failed", "delay"]));
}

#[test]
fn testSerializerJsonDetailedErrorMessagesEnabledByDefaultWithDebugEnabled() {
    let config = process(true, php_array![php_array!["serializer" => Value::Null]]).unwrap();
    assert_same(
        php_array![DETAILED_ERROR_MESSAGES => true],
        &default_context(&config),
    );
}

#[test]
fn testSerializerJsonDetailedErrorMessagesNotSetByDefaultWithDebugDisabled() {
    let config = process(false, php_array![php_array!["serializer" => Value::Null]]).unwrap();
    assert_same(php_array![], &default_context(&config));
}

/// `Places::$case`.
fn place(case: &str, value: &str) -> Value {
    Value::Object(EnumCase::new(PLACES, case, Some(Value::from(value))).object())
}

#[test]
fn testWorkflowEnumArcsNormalization() {
    let config = process(
        true,
        php_array![base(
            "workflows",
            php_array![
                "workflows" => php_array![
                    "enum" => php_array![
                        "supports" => php_array![SELF_CLASS],
                        "places" => php_array![place("A", "a"), place("B", "b"), place("C", "c")],
                        "initial_marking" => place("A", "a"),
                        "transitions" => php_array![
                            php_array![
                                "name" => "one",
                                "from" => php_array![place("A", "a")],
                                "to" => php_array![php_array!["place" => place("B", "b"), "weight" => 2]],
                            ],
                            php_array![
                                "name" => "two",
                                "from" => php_array!["place" => place("B", "b"), "weight" => 3],
                                "to" => php_array!["place" => place("C", "c")],
                            ],
                        ],
                    ],
                ],
            ],
        )],
    )
    .unwrap();
    let workflow = |path: &[&str]| {
        let mut full = vec!["workflows", "workflows", "enum"];
        full.extend_from_slice(path);
        at(&config, &full)
    };
    assert_same(php_array!["a"], &workflow(&["initial_marking"]));

    let arc =
        |place: &str, weight: i64| php_array![php_array!["place" => place, "weight" => weight]];
    assert_same("one", &workflow(&["transitions", "0", "name"]));
    assert_same(arc("a", 1), &workflow(&["transitions", "0", "from"]));
    assert_same(arc("b", 2), &workflow(&["transitions", "0", "to"]));

    assert_same("two", &workflow(&["transitions", "1", "name"]));
    assert_same(arc("b", 3), &workflow(&["transitions", "1", "from"]));
    assert_same(arc("c", 1), &workflow(&["transitions", "1", "to"]));
}

#[test]
fn testFormCsrfProtectionFieldAttrDoNotNormalizeKeys() {
    let config = process(
        false,
        php_array![php_array![
            "form" => php_array![
                "csrf_protection" => php_array![
                    "field_attr" => php_array!["data-example-attr" => "value"],
                ],
            ],
        ]],
    )
    .unwrap();
    assert_same(
        php_array!["data-example-attr" => "value"],
        &at(&config, &["form", "csrf_protection", "field_attr"]),
    );
}

#[test]
fn testInvalidHttpMethodOverride() {
    for method in ["CONNECT", "GET", "HEAD", "TRACE"] {
        assert_invalid(
            process(
                true,
                php_array![php_array!["allowed_http_method_override" => php_array![method]]],
            ),
            "The HTTP methods \"GET\", \"HEAD\", \"CONNECT\", and \"TRACE\" cannot be overridden.",
        );
    }
}

#[test]
fn testRemoteEventCanBeConfigured() {
    for key in ["remote_event", "remote-event"] {
        for enabled in [true, false] {
            let config = process(
                true,
                php_array![base(key, php_array!["enabled" => enabled])],
            )
            .unwrap();
            assert_same(
                php_array!["enabled" => enabled],
                &at(&config, &["remote_event"]),
            );
        }
    }
}

/// `processSmimeEncrypterConfig()`, on `platform`.
fn process_smime_encrypter_config(
    smime_encrypter: PhpArray,
    platform: Platform,
) -> Result<PhpArray, Error> {
    let mut smime_encrypter = smime_encrypter;
    smime_encrypter.union(&php_array!["repository" => "my_certificate_repository"]);
    symfony_config::composer::set_installed_versions([(
        "symfony/framework-bundle",
        Some("8.1.11.0"),
    )]);
    Processor::new().process_configuration(
        &Configuration::new(true, classes(), platform),
        &php_array![base(
            "mailer",
            php_array!["dsn" => "null://null", "smime_encrypter" => smime_encrypter],
        )],
    )
}

fn cipher(config: &PhpArray) -> Value {
    at(config, &["mailer", "smime_encrypter", "cipher"])
}

#[test]
fn testMailerSmimeEncrypterCipherAsConstantName() {
    let config =
        process_smime_encrypter_config(php_array!["cipher" => "AES_256_CBC"], openssl()).unwrap();
    assert_same(OPENSSL_CIPHER_AES_256_CBC, &cipher(&config));
    let config =
        process_smime_encrypter_config(php_array!["cipher" => "RC2_40"], openssl()).unwrap();
    assert_same(OPENSSL_CIPHER_RC2_40, &cipher(&config));
}

#[test]
fn testMailerSmimeEncrypterCipherAsConstantValue() {
    for value in [OPENSSL_CIPHER_AES_256_CBC, OPENSSL_CIPHER_RC2_40] {
        let config =
            process_smime_encrypter_config(php_array!["cipher" => value], openssl()).unwrap();
        assert_same(value, &cipher(&config));
    }
}

#[test]
fn testMailerSmimeEncrypterCipherDefaultsToNull() {
    let config = process_smime_encrypter_config(php_array![], openssl()).unwrap();
    assert_same(Value::Null, &cipher(&config));
}

#[test]
fn testMailerSmimeEncrypterCipherAsInvalidConstantName() {
    let e = process_smime_encrypter_config(php_array!["cipher" => "NOT_A_CIPHER"], openssl())
        .unwrap_err();
    assert!(e.class().is_invalid_argument(), "{:?}", e.class());
    assert_eq!(
        "\"NOT_A_CIPHER\" is not a valid OPENSSL cipher.",
        String::from_utf8_lossy(e.get_message())
    );
}

#[test]
fn testMailerSmimeEncrypterCipherAsInvalidConstantValue() {
    assert_invalid(
        process_smime_encrypter_config(php_array!["cipher" => 123_456], openssl()),
        "Invalid configuration for path \"framework.mailer.smime_encrypter.cipher\": You must provide a valid cipher.",
    );
}

#[test]
fn testMailerSmimeEncrypterCipherIsNotValidatedWithoutOpenssl() {
    // Upstream skips this when openssl is loaded; here the platform lacks it.
    let config =
        process_smime_encrypter_config(php_array!["cipher" => 123_456], Platform::default())
            .unwrap();
    assert_same(123_456, &cipher(&config));
    let config = process_smime_encrypter_config(php_array![], Platform::default()).unwrap();
    assert_same(Value::Null, &cipher(&config));
}

/// `getBundleDefaultConfig()`, in `FrameworkBundle`'s test environment:
/// no `FullStack`, every component installed, no Doctrine DBAL.
#[expect(clippy::too_many_lines, reason = "upstream's expected configuration")]
fn get_bundle_default_config() -> PhpArray {
    let empty = PhpArray::new;
    php_array![
        "http_method_override" => false,
        "allowed_http_method_override" => Value::Null,
        "handle_all_throwables" => true,
        "trust_x_sendfile_type_header" => "%env(bool:default::SYMFONY_TRUST_X_SENDFILE_TYPE_HEADER)%",
        "ide" => "%env(default::SYMFONY_IDE)%",
        "default_locale" => "en",
        "enabled_locales" => empty(),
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
            "stateless_token_ids" => empty(),
        ],
        "form" => php_array![
            "enabled" => true,
            "csrf_protection" => php_array![
                "enabled" => Value::Null, // defaults to csrf_protection.enabled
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
        "profiler" => php_array![
            "enabled" => false,
            "only_exceptions" => false,
            "only_main_requests" => false,
            "dsn" => "file:%kernel.cache_dir%/profiler",
            "collect" => true,
            "collect_parameter" => Value::Null,
            "collect_serializer_data" => true,
        ],
        "translator" => php_array![
            "enabled" => true,
            "fallbacks" => empty(),
            "cache_dir" => "%kernel.cache_dir%/translations",
            "logging" => false,
            "formatter" => "translator.formatter.default",
            "paths" => empty(),
            "default_path" => "%kernel.project_dir%/translations",
            "pseudo_localization" => php_array![
                "enabled" => false,
                "accents" => true,
                "expansion_factor" => 1.0,
                "brackets" => true,
                "parse_html" => false,
                "localizable_html_attributes" => empty(),
            ],
            "providers" => empty(),
            "globals" => empty(),
        ],
        "validation" => php_array![
            "enabled" => true,
            "enable_attributes" => true,
            "static_method" => php_array!["loadValidatorMetadata"],
            "translation_domain" => "validators",
            "disable_translation" => false,
            "property_metadata_existence_check" => false,
            "mapping" => php_array!["paths" => empty()],
            "auto_mapping" => empty(),
            "not_compromised_password" => php_array!["enabled" => true, "endpoint" => Value::Null],
            "email_validation_mode" => "html5",
        ],
        "serializer" => php_array![
            "default_context" => php_array!["foo" => "bar", DETAILED_ERROR_MESSAGES => true],
            "enabled" => true,
            "enable_attributes" => true,
            "mapping" => php_array!["paths" => empty()],
            "named_serializers" => empty(),
        ],
        "property_access" => php_array![
            "enabled" => true,
            "magic_call" => false,
            "magic_get" => true,
            "magic_set" => true,
            "throw_exception_on_invalid_index" => false,
            "throw_exception_on_invalid_property_path" => true,
        ],
        "type_info" => php_array!["enabled" => true, "aliases" => empty()],
        "property_info" => php_array!["enabled" => true, "with_constructor_extractor" => true],
        "router" => php_array![
            "enabled" => false,
            "default_uri" => Value::Null,
            "http_port" => 80,
            "https_port" => 443,
            "strict_requirements" => true,
            "utf8" => true,
        ],
        "session" => php_array![
            "enabled" => false,
            "storage_factory_id" => "session.storage.factory.native",
            "cookie_httponly" => true,
            "cookie_samesite" => "lax",
            "cookie_secure" => "auto",
            "metadata_update_threshold" => 0,
        ],
        "request" => php_array!["enabled" => false, "formats" => empty()],
        "assets" => php_array![
            "enabled" => true,
            "version_strategy" => Value::Null,
            "version" => Value::Null,
            "version_format" => "%%s?%%s",
            "base_path" => "",
            "base_urls" => empty(),
            "packages" => empty(),
            "json_manifest_path" => Value::Null,
            "strict_mode" => false,
        ],
        "asset_mapper" => php_array![
            "enabled" => true,
            "paths" => empty(),
            "excluded_patterns" => empty(),
            "server" => true,
            "public_prefix" => "/assets/",
            "missing_import_mode" => "warn",
            "extensions" => empty(),
            "importmap_path" => "%kernel.project_dir%/importmap.php",
            "importmap_polyfill" => "es-module-shims",
            "vendor_dir" => "%kernel.project_dir%/assets/vendor",
            "importmap_script_attributes" => empty(),
            "exclude_dotfiles" => true,
            "precompress" => php_array![
                "enabled" => false,
                "formats" => empty(),
                "extensions" => default_extensions(),
            ],
        ],
        "cache" => php_array![
            "pools" => empty(),
            "app" => "cache.adapter.filesystem",
            "system" => "cache.adapter.system",
            "directory" => "%kernel.share_dir%/pools/app",
            "default_redis_provider" => "redis://localhost",
            "default_valkey_provider" => "valkey://localhost",
            "default_memcached_provider" => "memcached://localhost",
            "default_doctrine_dbal_provider" => "database_connection",
            // No Doctrine DBAL.
            "default_pdo_provider" => Value::Null,
            "prefix_seed" => "_%kernel.project_dir%.%kernel.container_class%",
        ],
        "workflows" => php_array!["enabled" => false, "workflows" => empty()],
        "php_errors" => php_array!["log" => true, "throw" => true],
        "web_link" => php_array!["enabled" => true],
        "lock" => php_array![
            "enabled" => true,
            // SemaphoreStore::isSupported() is false: no sysvsem.
            "resources" => php_array!["default" => php_array!["flock"]],
        ],
        "semaphore" => php_array!["enabled" => true, "resources" => empty()],
        "messenger" => php_array![
            "enabled" => true,
            "routing" => empty(),
            "transports" => empty(),
            "failure_transport" => Value::Null,
            "serializer" => php_array![
                "default_serializer" => "messenger.transport.native_php_serializer",
                "symfony_serializer" => php_array!["format" => "json", "context" => empty()],
            ],
            "default_bus" => Value::Null,
            "buses" => php_array![
                "messenger.bus.default" => php_array![
                    "default_middleware" => php_array![
                        "enabled" => true,
                        "allow_no_handlers" => false,
                        "allow_no_senders" => true,
                    ],
                    "middleware" => empty(),
                ],
            ],
            "stop_worker_on_signals" => empty(),
        ],
        "disallow_search_engine_index" => true,
        "http_client" => php_array!["enabled" => true, "scoped_clients" => empty()],
        "mailer" => php_array![
            "dsn" => Value::Null,
            "transports" => empty(),
            "enabled" => true,
            "message_bus" => Value::Null,
            "headers" => empty(),
            "dkim_signer" => php_array![
                "enabled" => false,
                "options" => empty(),
                "key" => "",
                "domain" => "",
                "select" => "",
                "passphrase" => "",
            ],
            "smime_signer" => php_array![
                "enabled" => false,
                "key" => "",
                "certificate" => "",
                "passphrase" => Value::Null,
                "extra_certificates" => Value::Null,
                "sign_options" => Value::Null,
            ],
            "smime_encrypter" => php_array![
                "enabled" => false,
                "repository" => "",
                "cipher" => Value::Null,
            ],
        ],
        "notifier" => php_array![
            "enabled" => true,
            "message_bus" => Value::Null,
            "chatter_transports" => empty(),
            "texter_transports" => empty(),
            "channel_policy" => empty(),
            "admin_recipients" => empty(),
            "notification_on_failed_messages" => false,
        ],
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
            "private_headers" => empty(),
            "skip_response_headers" => empty(),
        ],
        "rate_limiter" => php_array!["enabled" => true, "limiters" => empty()],
        "uid" => php_array![
            "enabled" => true,
            "default_uuid_version" => 7,
            "name_based_uuid_version" => 5,
            "time_based_uuid_version" => 7,
            "uuid47_secret" => Value::Null,
        ],
        "html_sanitizer" => php_array!["enabled" => true, "sanitizers" => empty()],
        "scheduler" => php_array!["enabled" => true],
        "exceptions" => empty(),
        "webhook" => php_array![
            "enabled" => true,
            "routing" => empty(),
            "message_bus" => "messenger.default_bus",
            "event_header_name" => "Webhook-Event",
            "id_header_name" => "Webhook-Id",
            "signature_header_name" => "Webhook-Signature",
            "signing_algorithm" => "sha256",
        ],
        "remote_event" => php_array!["enabled" => true],
        "json_streamer" => php_array![
            "enabled" => true,
            "default_options" => php_array!["include_null_properties" => false],
        ],
    ]
}

#[test]
fn testNamedSerializersReservedName() {
    assert_invalid(
        process(
            true,
            php_array![php_array![
                "serializer" => php_array![
                    "named_serializers" => php_array![
                        "default" => php_array!["include_built_in_normalizers" => false],
                    ],
                ],
            ]],
        ),
        "Invalid configuration for path \"framework.serializer.named_serializers\": \"default\" is a reserved name.",
    );
}

#[test]
fn testTerminateOnCacheHitDeprecation() {
    let (result, deprecations) = symfony_deprecation_contracts::collect(|| {
        process(
            true,
            php_array![php_array![
                "http_cache" => php_array!["terminate_on_cache_hit" => true],
            ]],
        )
    });
    result.unwrap();
    assert!(
        deprecations.iter().any(|d| d.message
            == b"Since symfony/framework-bundle 8.1: Setting the \"framework.http_cache.terminate_on_cache_hit\" configuration option is deprecated. It will be removed in version 9.0."),
        "{deprecations:?}"
    );
}

/// `processConfiguration(new Configuration(true), [[$key => $value]])`.
#[track_caller]
fn processed(key: &str, value: PhpArray) -> PhpArray {
    process(true, php_array![php_array![key => value]])
        .unwrap_or_else(|e| panic!("{}", String::from_utf8_lossy(e.get_message())))
}

/// `[$method]` for each code.
fn code_methods(codes: &[(i64, &[&str])]) -> PhpArray {
    let mut array = PhpArray::new();
    for (code, methods) in codes {
        let methods = PhpArray::list(methods.iter().map(|m| Value::from(*m)));
        array.insert(
            Key::Int(*code),
            Value::Array(php_array!["methods" => methods]),
        );
    }
    array
}

#[test]
fn testHttpClientRetryFailedHttpCodesKeyedByCode() {
    let mut http_codes = PhpArray::new();
    for (code, value) in [
        (
            429,
            Value::Array(php_array!["methods" => php_array!["get"]]),
        ),
        (500, Value::Array(php_array!["methods" => "HEAD"])),
        (502, Value::Array(php_array!["GET"])),
        (503, Value::Bool(true)),
        (
            504,
            Value::Array(php_array!["code" => 504, "methods" => php_array!["GET"]]),
        ),
        (507, Value::from("get")),
    ] {
        http_codes.insert(Key::Int(code), value);
    }

    let config = processed(
        "http_client",
        php_array![
            "default_options" => php_array![
                "retry_failed" => php_array!["http_codes" => http_codes.clone()],
            ],
            "scoped_clients" => php_array![
                "foo" => php_array![
                    "base_uri" => "http://example.com",
                    "retry_failed" => php_array!["http_codes" => http_codes],
                ],
            ],
        ],
    );

    let expected = code_methods(&[
        (429, &["GET"]),
        (500, &["HEAD"]),
        (502, &["GET"]),
        (503, &[]),
        (504, &["GET"]),
        (507, &["GET"]),
    ]);
    assert_same(
        expected.clone(),
        &at(
            &config,
            &[
                "http_client",
                "default_options",
                "retry_failed",
                "http_codes",
            ],
        ),
    );
    assert_same(
        expected,
        &at(
            &config,
            &[
                "http_client",
                "scoped_clients",
                "foo",
                "retry_failed",
                "http_codes",
            ],
        ),
    );
}

#[test]
fn testHttpClientRetryFailedHttpCodesListItemsRequireTheCode() {
    assert_invalid(
        process(
            true,
            php_array![php_array![
                "http_client" => php_array![
                    "default_options" => php_array![
                        "retry_failed" => php_array![
                            "http_codes" => php_array![
                                php_array!["code" => 429],
                                php_array!["methods" => php_array!["GET"]],
                            ],
                        ],
                    ],
                ],
            ]],
        ),
        "The attribute \"code\" must be set for path \"framework.http_client.default_options.retry_failed.http_codes\".",
    );
}

/// `['services' => $services]`.
fn services(services: &[&str]) -> PhpArray {
    php_array!["services" => PhpArray::list(services.iter().map(|s| Value::from(*s)))]
}

#[test]
fn testValidationAutoMappingAcceptsTheServicesKey() {
    let mut auto_mapping = php_array![
        "App\\Entity\\" => services(&[]),
        "App\\Model\\" => services(&["foo", "bar"]),
        "App\\Dto\\" => php_array!["baz"],
    ];
    auto_mapping.push(Value::from("Foo\\")).unwrap();

    let config = processed("validation", php_array!["auto_mapping" => auto_mapping]);

    assert_same(
        php_array![
            "App\\Entity\\" => services(&[]),
            "App\\Model\\" => services(&["foo", "bar"]),
            "App\\Dto\\" => services(&["baz"]),
            "Foo\\" => services(&[]),
        ],
        &at(&config, &["validation", "auto_mapping"]),
    );
}

#[test]
fn testValidationAutoMappingAcceptsNullForANamespace() {
    let mut auto_mapping = php_array!["App\\Entity\\" => Value::Null];
    auto_mapping.push(Value::from("Foo\\")).unwrap();

    let config = processed("validation", php_array!["auto_mapping" => auto_mapping]);

    assert_same(
        php_array!["App\\Entity\\" => services(&[]), "Foo\\" => services(&[])],
        &at(&config, &["validation", "auto_mapping"]),
    );
}

#[test]
#[expect(clippy::approx_constant, reason = "the node's own example")]
fn testTranslatorGlobalsAcceptScalarValues() {
    // the example of the "translator.globals" node
    let config = processed(
        "translator",
        php_array![
            "globals" => php_array![
                "app_version" => 3.14,
                "{app_name}" => "My application",
                "{year}" => 2025,
                "{ratio}" => 0.5,
            ],
        ],
    );

    let global = |value: Value| php_array!["value" => value, "parameters" => php_array![]];
    assert_same(
        php_array![
            "app_version" => global(Value::Float(3.14)),
            "{app_name}" => global(Value::from("My application")),
            "{year}" => global(Value::Int(2025)),
            "{ratio}" => global(Value::Float(0.5)),
        ],
        &at(&config, &["translator", "globals"]),
    );
}

/// A workflow of `provideNamesWithDashes()`.
fn dashed_workflow() -> PhpArray {
    php_array![
        "supports" => php_array!["stdClass"],
        "places" => php_array!["draft", "done"],
        "transitions" => php_array![
            php_array!["name" => "finish", "from" => "draft", "to" => "done"],
        ],
    ]
}

#[rstest]
#[case::cache_pools("cache", php_array!["pools" => php_array!["cache.my-pool" => php_array!["adapter" => "cache.adapter.array"], "my-other-pool" => Value::Null]], &["cache", "pools"], &["cache.my-pool", "my-other-pool"])]
#[case::cache_pool_adapters("cache", php_array!["pools" => php_array!["cache.pool" => php_array!["adapters" => php_array!["app.my-provider" => "cache.adapter.redis"]]]], &["cache", "pools", "cache.pool", "adapters"], &["app.my-provider"])]
#[case::workflows("workflows", php_array!["workflows" => php_array!["my-workflow" => dashed_workflow()]], &["workflows", "workflows"], &["my-workflow"])]
#[case::workflows_without_the_workflows_key("workflows", php_array!["my-workflow" => dashed_workflow()], &["workflows", "workflows"], &["my-workflow"])]
#[case::request_formats("request", php_array!["formats" => php_array!["my-format" => "application/x-my-format"]], &["request", "formats"], &["my-format"])]
#[case::translation_providers("translator", php_array!["providers" => php_array!["my-provider" => php_array!["dsn" => "null://null"]]], &["translator", "providers"], &["my-provider"])]
#[case::named_serializers("serializer", php_array!["named_serializers" => php_array!["my-serializer" => php_array![]]], &["serializer", "named_serializers"], &["my-serializer"])]
#[case::lock_resources_without_the_resources_key("lock", php_array!["my-resource" => "flock"], &["lock", "resources"], &["my-resource"])]
#[case::semaphore_resources_without_the_resources_key("semaphore", php_array!["my-resource" => "flock"], &["semaphore", "resources"], &["my-resource"])]
#[case::mailer_transports("mailer", php_array!["transports" => php_array!["my-transport" => "null://null"]], &["mailer", "transports"], &["my-transport"])]
#[case::notifier_chatter_transports("notifier", php_array!["chatter_transports" => php_array!["my-transport" => "null://null"]], &["notifier", "chatter_transports"], &["my-transport"])]
#[case::notifier_texter_transports("notifier", php_array!["texter_transports" => php_array!["my-transport" => "null://null"]], &["notifier", "texter_transports"], &["my-transport"])]
#[case::notifier_channel_policy("notifier", php_array!["channel_policy" => php_array!["very-high" => "chat"]], &["notifier", "channel_policy"], &["very-high"])]
#[case::rate_limiters("rate_limiter", php_array!["limiters" => php_array!["my-limiter" => php_array!["policy" => "no_limit"]]], &["rate_limiter", "limiters"], &["my-limiter"])]
#[case::rate_limiters_without_the_limiters_key("rate_limiter", php_array!["my-limiter" => php_array!["policy" => "no_limit"]], &["rate_limiter", "limiters"], &["my-limiter"])]
#[case::html_sanitizers("html_sanitizer", php_array!["sanitizers" => php_array!["my-sanitizer" => php_array![]]], &["html_sanitizer", "sanitizers"], &["my-sanitizer"])]
fn testNamesWithDashesAreNotNormalized(
    #[case] key: &str,
    #[case] config: PhpArray,
    #[case] path: &[&str],
    #[case] expected_keys: &[&str],
) {
    let config = processed(key, config);

    let config = at(&config, path);
    let keys: Vec<Key> = config.as_array().unwrap().keys().cloned().collect();
    let expected: Vec<Key> = expected_keys.iter().map(|k| Key::from(*k)).collect();
    assert_eq!(expected, keys);
}

/// `array_column($array, 'name')`.
fn names(config: &Value) -> Value {
    Value::Array(PhpArray::list(
        config
            .as_array()
            .unwrap()
            .values()
            .map(|v| at(v.as_array().unwrap(), &["name"])),
    ))
}

#[test]
fn testWorkflowPlaceAndTransitionNamesWithDashesAreNotNormalized() {
    let config = processed(
        "workflows",
        php_array![
            "article" => php_array![
                "supports" => php_array!["stdClass"],
                "places" => php_array!["in-review" => Value::Null, "done" => Value::Null],
                "transitions" => php_array![
                    "to-done" => php_array!["from" => "in-review", "to" => "done"],
                ],
            ],
        ],
    );

    let article = ["workflows", "workflows", "article"];
    assert_same(
        php_array!["in-review", "done"],
        &names(&at(&config, &[&article[..], &["places"]].concat())),
    );
    assert_same(
        php_array!["to-done"],
        &names(&at(&config, &[&article[..], &["transitions"]].concat())),
    );
}

#[test]
fn testMessengerMiddlewareIdsWithDashesAreNotNormalized() {
    let config = processed(
        "messenger",
        php_array![
            "default_bus" => "command_bus",
            "buses" => php_array![
                "command_bus" => php_array![
                    "middleware" => php_array!["app.my-middleware" => php_array!["foo"]],
                ],
                "query_bus" => php_array![
                    "middleware" => php_array![
                        php_array!["app.my-middleware" => php_array!["bar"]],
                    ],
                ],
            ],
        ],
    );

    for (bus, name) in [("command_bus", "foo"), ("query_bus", "bar")] {
        assert_same(
            php_array![php_array!["id" => "app.my-middleware", "arguments" => php_array![name]],],
            &at(&config, &["messenger", "buses", bus, "middleware"]),
        );
    }
}

#[rstest]
#[case(Value::Null, "null")]
#[case(Value::Bool(true), "bool")]
fn testMailerHeaderWithoutValue(#[case] value: Value, #[case] type_name: &str) {
    let result = process(
        true,
        php_array![base(
            "mailer",
            php_array![
                "dsn" => "null://null",
                "headers" => php_array!["X-Foo" => value],
            ],
        )],
    );

    assert_invalid(
        result,
        &format!(
            "Invalid type for path \"framework.mailer.headers.X-Foo\". Expected \"array\", but got \"{type_name}\""
        ),
    );
}
