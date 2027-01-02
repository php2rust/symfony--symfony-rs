//! Port of `Tests/DependencyInjection/MainConfigurationTest.php`.
//!
//! The mock `AuthenticatorFactoryInterface` of `testFirewalls` is a
//! factory that counts its `addConfiguration()` calls.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/MainConfigurationTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_config::{ConfigurationInterface, Error as ConfigError, Processor};
use symfony_dependency_injection::{ContainerBuilder, Result};
use php2rs_rustfony_security_bundle::dependency_injection::MainConfiguration;
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::AuthenticatorFactoryInterface;
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::authenticator_factory_interface::Authenticators;
use symfony_security_http::authentication::ExposeSecurityLevel;

/// `MainConfigurationTest::$minimalConfig`.
fn minimal_config() -> PhpArray {
    php_array![
        "providers" => php_array!["stub" => php_array!["id" => "foo"]],
        "firewalls" => php_array!["stub" => PhpArray::new()],
    ]
}

/// `array_merge(static::$minimalConfig, $config)`.
fn merged(config: &PhpArray) -> PhpArray {
    let mut merged = minimal_config();
    for (key, value) in config.iter() {
        merged.insert(key.clone(), value.clone());
    }
    merged
}

/// `$processor->processConfiguration(new MainConfiguration([], []), $configs)`.
fn process(configs: Vec<PhpArray>) -> Result<PhpArray, ConfigError> {
    symfony_config::composer::set_installed_versions([(
        "symfony/security-bundle",
        Some("8.2.3.0"),
    )]);
    Processor::new().process_configuration(
        &MainConfiguration::new(vec![], vec![]),
        &PhpArray::list(configs.into_iter().map(Value::Array)),
    )
}

/// `$array[$k1][$k2]...`.
fn at(array: &PhpArray, path: &[&str]) -> Option<Value> {
    let mut value = Value::Array(array.clone());
    for key in path {
        value = value.as_array()?.get(&Key::from(*key))?.clone();
    }
    Some(value)
}

fn assert_invalid_configuration(result: Result<PhpArray, ConfigError>) {
    let error = result.expect_err("an InvalidConfigurationException");
    assert_eq!(
        error.class().name(),
        "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException"
    );
}

#[test]
fn testNoConfigForProvider() {
    let config = php_array!["providers" => php_array!["stub" => PhpArray::new()]];

    assert_invalid_configuration(process(vec![config]));
}

#[test]
fn testManyConfigForProvider() {
    let config = php_array![
        "providers" => php_array!["stub" => php_array!["id" => "foo", "chain" => PhpArray::new()]],
    ];

    assert_invalid_configuration(process(vec![config]));
}

#[test]
fn testCsrfAliases() {
    let config = merged(&php_array![
        "firewalls" => php_array![
            "stub" => php_array![
                "logout" => php_array![
                    "csrf_token_manager" => "a_token_manager",
                    "csrf_token_id" => "a_token_id",
                ],
            ],
        ],
    ]);

    let processed = process(vec![config]).unwrap();
    let logout = ["firewalls", "stub", "logout"];
    assert_eq!(
        at(&processed, &[&logout[..], &["csrf_token_manager"]].concat()),
        Some(Value::from("a_token_manager"))
    );
    assert_eq!(
        at(&processed, &[&logout[..], &["csrf_token_id"]].concat()),
        Some(Value::from("a_token_id"))
    );
}

#[rstest]
#[case::custom_token_manager("custom_token_manager", true, Some("a_token_manager"))]
#[case::default_token_manager("default_token_manager", true, Some("security.csrf.token_manager"))]
#[case::disabled_csrf("disabled_csrf", false, None)]
#[case::empty("empty", false, None)]
fn testLogoutCsrf(
    #[case] firewall_name: &str,
    #[case] enabled: bool,
    #[case] token_manager: Option<&str>,
) {
    let config = merged(&php_array![
        "firewalls" => php_array![
            "custom_token_manager" => php_array![
                "logout" => php_array![
                    "csrf_token_manager" => "a_token_manager",
                    "csrf_token_id" => "a_token_id",
                ],
            ],
            "default_token_manager" => php_array![
                "logout" => php_array!["enable_csrf" => true, "csrf_token_id" => "a_token_id"],
            ],
            "disabled_csrf" => php_array!["logout" => php_array!["enable_csrf" => false]],
            "empty" => php_array!["logout" => true],
        ],
    ]);

    let processed = process(vec![config]).unwrap();
    let logout = at(&processed, &["firewalls", firewall_name, "logout"]).unwrap();
    let logout = logout.as_array().unwrap();

    // assertEquals($enabled, ...): null equals false.
    assert_eq!(
        logout
            .get(&Key::from("enable_csrf"))
            .is_some_and(Value::is_truthy),
        enabled
    );
    match token_manager {
        Some(manager) => {
            assert_eq!(
                (
                    logout.get(&Key::from("csrf_token_manager")).cloned(),
                    logout.get(&Key::from("csrf_token_id")).cloned()
                ),
                (Some(Value::from(manager)), Some(Value::from("a_token_id")))
            );
        }
        None => assert!(!logout.contains_key(&Key::from("csrf_token_manager"))),
    }
}

#[test]
fn testLogoutDeleteCookies() {
    let config = merged(&php_array![
        "firewalls" => php_array![
            "stub" => php_array![
                "logout" => php_array![
                    "delete_cookies" => php_array![
                        "my_cookie" => php_array![
                            "path" => "/",
                            "domain" => "example.org",
                            "secure" => true,
                            "samesite" => "none",
                            "partitioned" => true,
                        ],
                    ],
                ],
            ],
        ],
    ]);

    let processed = process(vec![config]).unwrap();
    let cookie = at(
        &processed,
        &["firewalls", "stub", "logout", "delete_cookies", "my_cookie"],
    )
    .unwrap();
    assert!(cookie.identical(&Value::Array(php_array![
        "path" => "/",
        "domain" => "example.org",
        "secure" => true,
        "samesite" => "none",
        "partitioned" => true,
    ])));
}

#[test]
fn testDefaultUserCheckers() {
    let processed = process(vec![minimal_config()]).unwrap();

    assert_eq!(
        at(&processed, &["firewalls", "stub", "user_checker"]),
        Some(Value::from("security.user_checker"))
    );
}

#[test]
fn testUserCheckers() {
    let config = merged(&php_array![
        "firewalls" => php_array!["stub" => php_array!["user_checker" => "app.henk_checker"]],
    ]);

    let processed = process(vec![config]).unwrap();

    assert_eq!(
        at(&processed, &["firewalls", "stub", "user_checker"]),
        Some(Value::from("app.henk_checker"))
    );
}

#[test]
fn testConfigMergeWithAccessDecisionManager() {
    let config = merged(&php_array![
        "access_decision_manager" => php_array!["strategy" => MainConfiguration::STRATEGY_UNANIMOUS],
    ]);

    let processed = process(vec![config, PhpArray::new()]).unwrap();

    assert_eq!(
        at(&processed, &["access_decision_manager", "strategy"]),
        Some(Value::from(MainConfiguration::STRATEGY_UNANIMOUS))
    );
}

#[test]
fn testEraseCredentialsDeprecation() {
    let config = merged(&php_array!["erase_credentials" => false]);

    let (result, deprecations) = symfony_deprecation_contracts::collect(|| process(vec![config]));
    result.unwrap();

    let messages: Vec<String> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    assert_eq!(
        messages,
        [
            "Since symfony/security-bundle 8.1: Setting the \"security.erase_credentials\" configuration option is deprecated. It will be removed in Symfony 9.0, as the \"eraseCredentials()\" method was removed in Symfony 8.0."
        ]
    );
}

/// The mock factory of `testFirewalls`: `getKey()` gives `key`,
/// `addConfiguration()` is counted.
#[derive(Debug, Default)]
struct CountingFactory {
    add_configuration_calls: AtomicUsize,
}

impl AuthenticatorFactoryInterface for CountingFactory {
    fn get_priority(&self) -> i64 {
        0
    }

    fn get_key(&self) -> &'static str {
        "key"
    }

    fn add_configuration(&self, _: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        self.add_configuration_calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn create_authenticator(
        &self,
        _: &mut ContainerBuilder,
        _: &str,
        _: &PhpArray,
        _: Option<&str>,
    ) -> Result<Authenticators> {
        Ok(Authenticators::Many(vec![]))
    }
}

#[test]
fn testFirewalls() {
    let factory = Arc::new(CountingFactory::default());

    let configuration = MainConfiguration::new(vec![factory.clone()], vec![]);
    configuration.get_config_tree_builder().unwrap();

    assert_eq!(factory.add_configuration_calls.load(Ordering::SeqCst), 1);
}

#[rstest]
#[case::default(PhpArray::new(), ExposeSecurityLevel::None)]
#[case::none(php_array!["expose_security_errors" => ExposeSecurityLevel::None.to_value()], ExposeSecurityLevel::None)]
#[case::account_status(php_array!["expose_security_errors" => ExposeSecurityLevel::AccountStatus.to_value()], ExposeSecurityLevel::AccountStatus)]
#[case::all(php_array!["expose_security_errors" => ExposeSecurityLevel::All.to_value()], ExposeSecurityLevel::All)]
#[case::none_string(php_array!["expose_security_errors" => "none"], ExposeSecurityLevel::None)]
#[case::account_status_string(php_array!["expose_security_errors" => "account_status"], ExposeSecurityLevel::AccountStatus)]
#[case::all_string(php_array!["expose_security_errors" => "all"], ExposeSecurityLevel::All)]
fn testExposeSecurityErrors(
    #[case] config: PhpArray,
    #[case] expected_expose_security_errors: ExposeSecurityLevel,
) {
    let processed = process(vec![merged(&config)]).unwrap();

    assert_eq!(
        (
            at(&processed, &["expose_security_errors"])
                .as_ref()
                .and_then(ExposeSecurityLevel::from_value),
            processed.contains_key(&Key::from("hide_user_not_found"))
        ),
        (Some(expected_expose_security_errors), false)
    );
}

/// The directives `clear_site_data` accepts.
const DIRECTIVES: [&str; 8] = [
    "*",
    "cache",
    "cookies",
    "storage",
    "clientHints",
    "executionContexts",
    "prefetchCache",
    "prerenderCache",
];

/// The minimal configuration with `stub`'s logout `clear_site_data`.
fn clear_site_data_config(clear_site_data: Value) -> PhpArray {
    merged(&php_array![
        "firewalls" => php_array![
            "stub" => php_array!["logout" => php_array!["clear_site_data" => clear_site_data]],
        ],
    ])
}

#[test]
fn testClearSiteDataDirectivesAcceptAllSupportedValues() {
    let directives = Value::Array(PhpArray::list(DIRECTIVES.map(Value::from)));
    let config = clear_site_data_config(directives.clone());

    let processed = process(vec![config]).unwrap();

    assert!(
        at(
            &processed,
            &["firewalls", "stub", "logout", "clear_site_data"]
        )
        .unwrap()
        .identical(&directives)
    );
}

#[test]
fn testClearSiteDataDirectivesAcceptStringList() {
    let config = clear_site_data_config(Value::from("clientHints, prefetchCache, prerenderCache"));

    let processed = process(vec![config]).unwrap();

    assert!(
        at(
            &processed,
            &["firewalls", "stub", "logout", "clear_site_data"]
        )
        .unwrap()
        .identical(&Value::Array(php_array![
            "clientHints",
            "prefetchCache",
            "prerenderCache"
        ]))
    );
}

#[test]
fn testClearSiteDataDirectivesRejectsUnknownValue() {
    let config = clear_site_data_config(Value::Array(php_array!["unknown_directive"]));

    assert_invalid_configuration(process(vec![config]));
}

#[rstest]
#[case::providers(
    php_array!["providers" => php_array!["my-provider" => php_array!["id" => "foo"]]],
    &[Key::from("providers")],
    &["my-provider"],
)]
#[case::firewalls(
    php_array!["firewalls" => php_array!["my-firewall" => PhpArray::new()]],
    &[Key::from("firewalls")],
    &["my-firewall"],
)]
#[case::password_hashers(
    php_array!["password_hashers" => php_array!["my-hasher" => "auto"]],
    &[Key::from("password_hashers")],
    &["my-hasher"],
)]
#[case::role_hierarchy(
    php_array!["role_hierarchy" => php_array!["ROLE-ADMIN" => "ROLE_USER", "editor-in-chief" => "ROLE_USER"]],
    &[Key::from("role_hierarchy")],
    &["ROLE-ADMIN", "editor-in-chief"],
)]
#[case::access_control_attributes(
    php_array!["access_control" => php_array![php_array!["attributes" => php_array!["my-attribute" => "foo"]]]],
    &[Key::from("access_control"), Key::Int(0), Key::from("attributes")],
    &["my-attribute"],
)]
fn testNamesWithDashesAreNotNormalized(
    #[case] config: PhpArray,
    #[case] path: &[Key],
    #[case] expected_keys: &[&str],
) {
    let mut config = Value::Array(process(vec![merged(&config)]).unwrap());
    for key in path {
        let value = config.as_array().unwrap().get(key).unwrap().clone();
        config = value;
    }

    let keys: Vec<Key> = config.as_array().unwrap().keys().cloned().collect();
    let expected: Vec<Key> = expected_keys.iter().map(|&key| Key::from(key)).collect();
    assert_eq!(keys, expected);
}

/// The refusal of `$minimalConfig` with a `main` firewall.
fn assert_firewall_refused(firewall: PhpArray, message: &str) {
    let error = process(vec![merged(
        &php_array!["firewalls" => php_array!["main" => firewall]],
    )])
    .expect_err("an InvalidConfigurationException");
    let shown = String::from_utf8_lossy(error.get_message()).into_owned();
    assert!(shown.contains(message), "{shown}");
    assert_invalid_configuration(Err(error));
}

#[test]
fn testSwitchUserPathCannotBeEmpty() {
    assert_firewall_refused(
        php_array!["switch_user" => php_array!["path" => ""]],
        "The path \"security.firewalls.main.switch_user.path\" cannot contain an empty value, but got \"\".",
    );
}

#[test]
fn testEntryPointAndEntryPointPathCannotBeUsedTogether() {
    assert_firewall_refused(
        php_array!["entry_point" => "form_login", "entry_point_path" => "/login"],
        "\"entry_point\" and \"entry_point_path\" cannot be used together.",
    );
}

/// What processing `$minimalConfig` with an access control rule gives, and
/// its deprecations.
fn process_rule(rule: PhpArray) -> (PhpArray, Vec<String>) {
    let (processed, seen) = symfony_deprecation_contracts::collect(|| {
        process(vec![merged(
            &php_array!["access_control" => php_array![rule]],
        )])
        .unwrap()
    });
    let seen = seen
        .iter()
        .map(|seen| String::from_utf8_lossy(&seen.message).into_owned())
        .collect();
    (processed, seen)
}

#[rstest]
#[case(Value::Array(php_array!["ROLE_ADMIN", "ROLE_USER"]), &["ROLE_ADMIN", "ROLE_USER"])]
#[case(Value::from("ROLE_ADMIN, ROLE_USER"), &["ROLE_ADMIN", "ROLE_USER"])]
fn testConfiguringManyAccessControlRuleRolesIsDeprecated(
    #[case] roles: Value,
    #[case] resulting_roles: &[&str],
) {
    let (processed, seen) = process_rule(php_array!["path" => "/", "roles" => roles]);

    assert_eq!(
        seen,
        [
            "Since symfony/security-bundle 8.2: Configuring an access control rule with many \"roles\" is deprecated, use \"allow_if\" or role hierarchy instead."
        ]
    );

    let rules = at(&processed, &["access_control"]).unwrap();
    let rule = rules.as_array().unwrap().values().next().unwrap();
    let mut roles: Vec<String> = at(rule.as_array().unwrap(), &["roles"])
        .unwrap()
        .as_array()
        .unwrap()
        .values()
        .map(crate::definitions::text)
        .collect();
    roles.sort();
    assert_eq!(roles, resulting_roles);
}

#[test]
fn testConfiguringAccessControlRuleRolesAndAllowIfIsDeprecated() {
    let (_, seen) = process_rule(php_array![
        "path" => "/",
        "roles" => "ROLE_USER",
        "allow_if" => "is_granted(\"ROLE_ADMIN\")",
    ]);

    assert_eq!(
        seen,
        [
            "Since symfony/security-bundle 8.2: Configuring both an access control rule \"allow_if\" and \"roles\" is deprecated, update \"allow_if\" instead."
        ]
    );
}
