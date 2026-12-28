//! Port of `Tests/DependencyInjection/CompleteConfigurationTestCase.php`:
//! the tests, as functions of the loader the concrete test uses.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/CompleteConfigurationTestCase.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::{Definition, Reference};

use super::{Loader, assert_equals, at, reference_id};

const AUTHENTICATOR_MANAGER: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticatorManager";
const CSRF_TOKEN_BADGE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\CsrfTokenBadge";
const REMEMBER_ME_BADGE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\RememberMeBadge";
const PATH_REQUEST_MATCHER: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcher\\PathRequestMatcher";
const METHOD_REQUEST_MATCHER: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcher\\MethodRequestMatcher";
const HOST_REQUEST_MATCHER: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcher\\HostRequestMatcher";
const PORT_REQUEST_MATCHER: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcher\\PortRequestMatcher";
const ATTRIBUTES_REQUEST_MATCHER: &str =
    "Symfony\\Component\\HttpFoundation\\RequestMatcher\\AttributesRequestMatcher";
const PLAINTEXT_PASSWORD_HASHER: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\PlaintextPasswordHasher";
const PBKDF2_PASSWORD_HASHER: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\Pbkdf2PasswordHasher";
const NATIVE_PASSWORD_HASHER: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\NativePasswordHasher";
const SODIUM_PASSWORD_HASHER: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\SodiumPasswordHasher";
const USER_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\UserCheckerInterface";
const AFFIRMATIVE_STRATEGY: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Strategy\\AffirmativeStrategy";
const ACCESS_DECISION_MANAGER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AccessDecisionManager";
/// `\PASSWORD_BCRYPT`.
const PASSWORD_BCRYPT: &str = "2y";
/// `\PASSWORD_ARGON2I`.
const PASSWORD_ARGON2I: &str = "argon2i";
const INVALID_CONFIGURATION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";

fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// The values of an `IteratorArgument`.
fn iterator_values(value: &Value) -> PhpArray {
    IteratorArgument::from_value(value)
        .unwrap_or_else(|| panic!("not an iterator argument: {value:?}"))
        .values()
}

/// `expectException(InvalidConfigurationException::class)`,
/// `expectExceptionMessage($message)` and `getContainer($file)`.
fn assert_invalid_configuration(loader: Loader, file: &str, message: &str) {
    let error = loader.try_get_container(file).expect_err("an exception");
    assert_eq!(error.class(), INVALID_CONFIGURATION, "{}", error.message());
    assert!(error.message().contains(message), "{}", error.message());
}

pub fn testAuthenticatorManager(loader: Loader) {
    let container = loader.get_container("authenticator_manager");

    let authenticator_manager = container
        .get_definition("security.authenticator.manager.main")
        .unwrap();
    assert_eq!(
        authenticator_manager.class().as_deref(),
        Some(AUTHENTICATOR_MANAGER)
    );

    // required badges
    assert_equals(
        php_array![CSRF_TOKEN_BADGE, REMEMBER_ME_BADGE],
        &authenticator_manager.argument(6).unwrap(),
    );

    // login link
    let expired_storage_id = "security.authenticator.expired_login_link_storage.main";
    let expired_storage = container.get_definition(expired_storage_id).unwrap();
    assert_eq!(
        reference_id(&expired_storage.argument(0).unwrap()),
        "cache.redis"
    );
    // assertEquals(3600, (string) ...)
    assert_eq!(
        expired_storage
            .argument(1)
            .unwrap()
            .to_php_string()
            .unwrap()
            .to_string_lossy(),
        "3600"
    );

    let linker_id = "security.authenticator.login_link_handler.main";
    let linker = container.get_definition(linker_id).unwrap();
    assert_equals(
        php_array!["route_name" => "login_check", "lifetime" => 3600],
        &linker.argument(3).unwrap(),
    );

    let hasher = container
        .get_definition(&reference_id(&linker.argument(2).unwrap()))
        .unwrap();
    assert_equals(php_array!["id", "email"], &hasher.argument(1).unwrap());
    assert_eq!(
        reference_id(&hasher.argument(3).unwrap()),
        expired_storage_id
    );
    assert_equals(1, &hasher.argument(4).unwrap());

    let authenticator = container
        .get_definition("security.authenticator.login_link.main")
        .unwrap();
    assert_eq!(reference_id(&authenticator.argument(0).unwrap()), linker_id);
    assert_equals(
        php_array!["check_route" => "login_check", "check_post_only" => true],
        &authenticator.argument(4).unwrap(),
    );

    // login throttling
    let listener = container
        .get_definition("security.listener.login_throttling.main")
        .unwrap();
    assert_eq!(
        reference_id(&listener.argument(1).unwrap()),
        "app.rate_limiter"
    );
}

pub fn testRolesHierarchy(loader: Loader) {
    let container = loader.get_container("container1");
    assert_equals(
        php_array![
            "ROLE_ADMIN" => php_array!["ROLE_USER"],
            "ROLE_SUPER_ADMIN" => php_array!["ROLE_USER", "ROLE_ADMIN", "ROLE_ALLOWED_TO_SWITCH"],
            "ROLE_REMOTE" => php_array!["ROLE_USER", "ROLE_ADMIN"],
        ],
        &container
            .get_parameter("security.role_hierarchy.roles")
            .unwrap(),
    );
}

pub fn testUserProviders(loader: Loader) {
    let container = loader.get_container("container1");

    let providers: Vec<String> = container
        .get_service_ids()
        .into_iter()
        .filter(|key| key.starts_with("security.user.provider.concrete"))
        .collect();

    let expected_providers = [
        "security.user.provider.concrete.default",
        "security.user.provider.concrete.digest",
        "security.user.provider.concrete.basic",
        "security.user.provider.concrete.service",
        "security.user.provider.concrete.chain",
    ];

    let mut sorted = providers;
    sorted.sort();
    let mut expected = expected_providers.map(str::to_owned).to_vec();
    expected.sort();
    assert_eq!(sorted, expected);

    // chain provider
    assert_equals(
        php_array![Value::from(IteratorArgument::new(php_array![
            reference("user.manager"),
            reference("security.user.provider.concrete.basic"),
        ]))],
        &Value::Array(
            container
                .get_definition("security.user.provider.concrete.chain")
                .unwrap()
                .arguments(),
        ),
    );
}

/// `'secure'`'s, `'host'`'s and `'with_user_checker'`'s firewall config
/// arguments, as upstream expects them.
fn expected_firewall_configs() -> PhpArray {
    php_array![
        php_array![
            "simple",
            "security.user_checker",
            ".security.request_matcher.rud_2nr",
            false,
            false,
            "",
            "",
            "",
            "",
            "",
            PhpArray::new(),
            Value::Null,
            Value::Null,
        ],
        php_array![
            "secure",
            "security.user_checker",
            Value::Null,
            true,
            true,
            "security.user.provider.concrete.default",
            Value::Null,
            "security.authenticator.form_login.secure",
            Value::Null,
            Value::Null,
            php_array![
                "switch_user",
                "x509",
                "remote_user",
                "form_login",
                "http_basic",
                "remember_me",
            ],
            php_array![
                "parameter" => "_switch_user",
                "role" => "ROLE_ALLOWED_TO_SWITCH",
                "target_route" => Value::Null,
                "path" => Value::Null,
                "enable_csrf" => Value::Null,
                "csrf_token_id" => "switch_user",
                "csrf_parameter" => "_csrf_token",
            ],
            php_array![
                "csrf_parameter" => "_csrf_token",
                "csrf_token_id" => "logout",
                "path" => "/logout",
                "target" => "/",
                "invalidate_session" => true,
                "delete_cookies" => PhpArray::new(),
                "enable_csrf" => Value::Null,
                "clear_site_data" => PhpArray::new(),
            ],
        ],
        php_array![
            "host",
            "security.user_checker",
            ".security.request_matcher.ap9sh8g",
            true,
            false,
            "security.user.provider.concrete.default",
            "host",
            "security.authenticator.http_basic.host",
            Value::Null,
            Value::Null,
            php_array!["http_basic"],
            Value::Null,
            Value::Null,
        ],
        php_array![
            "with_user_checker",
            "app.user_checker",
            Value::Null,
            true,
            false,
            "security.user.provider.concrete.default",
            "with_user_checker",
            "security.authenticator.http_basic.with_user_checker",
            Value::Null,
            Value::Null,
            php_array!["http_basic"],
            Value::Null,
            Value::Null,
        ],
    ]
}

/// A firewall config argument as upstream compares it: references and
/// strings by their string.
fn config_argument(value: &Value) -> Value {
    Reference::from_value(value).map_or_else(|| value.clone(), |r| Value::from(r.id()))
}

pub fn testFirewalls(loader: Loader) {
    let container = loader.get_container("container1");
    let arguments = container
        .get_definition("security.firewall.map")
        .unwrap()
        .arguments();
    let mut listeners = PhpArray::new();
    let mut configs = PhpArray::new();
    for context_id in iterator_values(&at(&Value::Array(arguments), 1_i64)).keys() {
        let context_def = container
            .get_definition(
                &context_id
                    .to_value()
                    .to_php_string()
                    .unwrap()
                    .to_string_lossy(),
            )
            .unwrap();
        let arguments = context_def.arguments();
        listeners
            .push(Value::Array(PhpArray::list(
                iterator_values(&at(&Value::Array(arguments.clone()), 0_i64))
                    .values()
                    .map(|v| Value::from(reference_id(v))),
            )))
            .unwrap();

        let config_def = container
            .get_definition(&reference_id(&at(&Value::Array(arguments), 3_i64)))
            .unwrap();
        configs
            .push(Value::Array(PhpArray::list(
                config_def.arguments().values().map(config_argument),
            )))
            .unwrap();
    }

    // the IDs of the services are case-sensitive or insensitive depending on
    // the Symfony version. Transform them to lowercase to simplify tests.
    let mut configs: Vec<Vec<Value>> = configs
        .values()
        .map(|config| config.as_array().unwrap().values().cloned().collect())
        .collect();
    for i in [0, 2] {
        let lower = configs[i][2]
            .to_php_string()
            .unwrap()
            .to_string_lossy()
            .to_lowercase();
        configs[i][2] = Value::from(lower);
    }
    let configs = PhpArray::list(
        configs
            .into_iter()
            .map(|config| Value::Array(PhpArray::list(config))),
    );

    assert_equals(expected_firewall_configs(), &Value::Array(configs));

    assert_equals(
        php_array![
            PhpArray::new(),
            php_array![
                "security.channel_listener",
                "security.firewall.authenticator.secure",
                "security.authentication.switchuser_listener.secure",
                "security.access_listener",
            ],
            php_array![
                "security.channel_listener",
                "security.context_listener.0",
                "security.firewall.authenticator.host",
                "security.access_listener",
            ],
            php_array![
                "security.channel_listener",
                "security.context_listener.1",
                "security.firewall.authenticator.with_user_checker",
                "security.access_listener",
            ],
        ],
        &Value::Array(listeners),
    );

    assert!(
        !container.has_alias(USER_CHECKER_INTERFACE),
        "No user checker alias is registered when custom user checker services are registered"
    );
}

pub fn testFirewallRequestMatchers(loader: Loader) {
    let container = loader.get_container("container1");

    let arguments = container
        .get_definition("security.firewall.map")
        .unwrap()
        .arguments();
    let mut matchers = Vec::new();

    for reference in iterator_values(&at(&Value::Array(arguments), 1_i64)).values() {
        if let Some(reference) = Reference::from_value(reference) {
            let definition = container.get_definition(reference.id()).unwrap();
            matchers.push(definition.argument(0).unwrap());
        }
    }

    assert_eq!(matchers.len(), 2);

    let definition = |matchers: &Value, i: i64| {
        container
            .get_definition(&reference_id(&at(matchers, i)))
            .unwrap()
    };

    assert_eq!(matchers[0].as_array().unwrap().len(), 1);
    let def = definition(&matchers[0], 0);
    assert_eq!(def.class().as_deref(), Some(PATH_REQUEST_MATCHER));
    assert_eq!(def.argument(0).unwrap(), Value::from("/login"));

    assert_eq!(matchers[1].as_array().unwrap().len(), 3);
    let def = definition(&matchers[1], 0);
    assert_eq!(def.class().as_deref(), Some(METHOD_REQUEST_MATCHER));
    assert_eq!(
        def.argument(0).unwrap(),
        Value::Array(php_array!["GET", "POST"])
    );
    let def = definition(&matchers[1], 1);
    assert_eq!(def.class().as_deref(), Some(PATH_REQUEST_MATCHER));
    assert_eq!(def.argument(0).unwrap(), Value::from("/test"));
    let def = definition(&matchers[1], 2);
    assert_eq!(def.class().as_deref(), Some(HOST_REQUEST_MATCHER));
    assert_eq!(def.argument(0).unwrap(), Value::from("foo\\.example\\.org"));
}

pub fn testUserCheckerAliasIsRegistered(loader: Loader) {
    let container = loader.get_container("no_custom_user_checker");

    assert!(
        container.has_alias(USER_CHECKER_INTERFACE),
        "Alias for user checker is registered when no custom user checker service is registered"
    );
    assert!(
        !container
            .get_alias(USER_CHECKER_INTERFACE)
            .unwrap()
            .is_public()
    );
}

pub fn testAccess(loader: Loader) {
    let container = loader.get_container("container1");

    let mut rules = Vec::new();
    for call in container
        .get_definition("security.access_map")
        .unwrap()
        .method_calls()
        .values()
    {
        if at(call, 0_i64) == Value::from("add") {
            let arguments = at(call, 1_i64);
            rules.push((
                reference_id(&at(&arguments, 0_i64)),
                at(&arguments, 1_i64),
                at(&arguments, 2_i64),
            ));
        }
    }

    let mut matcher_ids: Vec<String> = Vec::new();
    for (matcher_id, attributes, channel) in rules {
        let request_matcher = container.get_definition(&matcher_id).unwrap();

        assert!(!matcher_ids.contains(&matcher_id));
        matcher_ids.push(matcher_id);

        let matchers = request_matcher.argument(0).unwrap();
        let definition = |i: i64| {
            container
                .get_definition(&reference_id(&at(&matchers, i)))
                .unwrap()
        };
        match matcher_ids.len() {
            1 => {
                assert_equals(php_array!["ROLE_USER"], &attributes);
                assert_equals("https", &channel);
                assert_eq!(matchers.as_array().unwrap().len(), 3);
                let def = definition(0);
                assert_eq!(def.class().as_deref(), Some(METHOD_REQUEST_MATCHER));
                assert_eq!(
                    def.argument(0).unwrap(),
                    Value::Array(php_array!["GET", "POST"])
                );
                let def = definition(1);
                assert_eq!(def.class().as_deref(), Some(PATH_REQUEST_MATCHER));
                assert_eq!(def.argument(0).unwrap(), Value::from("/blog/524"));
                let def = definition(2);
                assert_eq!(def.class().as_deref(), Some(PORT_REQUEST_MATCHER));
                assert_eq!(def.argument(0).unwrap(), Value::Int(8000));
            }
            2 => {
                assert_equals(php_array!["IS_AUTHENTICATED_ANONYMOUSLY"], &attributes);
                assert!(channel.is_null());
                assert_eq!(matchers.as_array().unwrap().len(), 1);
                let def = definition(0);
                assert_eq!(def.class().as_deref(), Some(PATH_REQUEST_MATCHER));
                assert_eq!(def.argument(0).unwrap(), Value::from("/blog/.*"));
            }
            3 => {
                let expression = container
                    .get_definition(&reference_id(&at(&attributes, 0_i64)))
                    .unwrap()
                    .argument(0)
                    .unwrap();
                assert_equals("token.getUserIdentifier() matches '/^admin/'", &expression);
            }
            4 => {
                assert_equals(php_array!["ROLE_ADMIN"], &attributes);
                let def = definition(0);
                assert_eq!(def.class().as_deref(), Some(ATTRIBUTES_REQUEST_MATCHER));
                assert_eq!(
                    def.argument(0).unwrap(),
                    Value::Array(php_array![
                        "_controller" => "AdminController::index",
                        "_route" => "admin",
                    ])
                );
            }
            _ => {}
        }
    }

    assert_eq!(matcher_ids.len(), 4);
}

pub fn testMerge(loader: Loader) {
    let container = loader.get_container("merge");

    assert_equals(
        php_array![
            "FOO" => php_array!["MOO"],
            "ADMIN" => php_array!["USER"],
        ],
        &container
            .get_parameter("security.role_hierarchy.roles")
            .unwrap(),
    );
}

/// A hasher config with the defaults of `password_hashers`.
fn hasher_config(algorithm: &str, overrides: &PhpArray) -> Value {
    let mut config = php_array![
        "algorithm" => algorithm,
        "hash_algorithm" => "sha512",
        "key_length" => 40,
        "ignore_case" => false,
        "encode_as_base64" => true,
        "iterations" => 5000,
        "cost" => Value::Null,
        "memory_cost" => Value::Null,
        "time_cost" => Value::Null,
        "migrate_from" => PhpArray::new(),
    ];
    for (key, value) in overrides.iter() {
        config.insert(key.clone(), value.clone());
    }
    Value::Array(config)
}

fn hasher_class(class: &str, arguments: PhpArray) -> Value {
    Value::Array(php_array!["class" => class, "arguments" => arguments])
}

/// The hashers of `User1` to `User6`, which all the hasher fixtures share,
/// and `User7`'s.
fn expected_hashers(user7: Value) -> Value {
    Value::Array(php_array![php_array![
        "JMS\\FooBundle\\Entity\\User1" => hasher_class(PLAINTEXT_PASSWORD_HASHER, php_array![false]),
        "JMS\\FooBundle\\Entity\\User2" => hasher_config(
            "sha1",
            &php_array!["encode_as_base64" => false, "iterations" => 5],
        ),
        "JMS\\FooBundle\\Entity\\User3" => hasher_config("md5", &PhpArray::new()),
        "JMS\\FooBundle\\Entity\\User4" => reference("security.hasher.foo"),
        "JMS\\FooBundle\\Entity\\User5" => hasher_class(
            PBKDF2_PASSWORD_HASHER,
            php_array!["sha1", false, 5, 30],
        ),
        "JMS\\FooBundle\\Entity\\User6" => hasher_class(
            NATIVE_PASSWORD_HASHER,
            php_array![8, 102_400, 15],
        ),
        "JMS\\FooBundle\\Entity\\User7" => user7,
    ]])
}

fn hasher_factory_arguments(container: &symfony_dependency_injection::ContainerBuilder) -> Value {
    Value::Array(
        container
            .get_definition("security.password_hasher_factory")
            .unwrap()
            .arguments(),
    )
}

pub fn testHashers(loader: Loader) {
    let container = loader.get_container("container1");

    assert_equals(
        expected_hashers(hasher_config("auto", &PhpArray::new())),
        &hasher_factory_arguments(&container),
    );
}

pub fn testHashersWithLibsodium(loader: Loader) {
    let container = loader.get_container("sodium_hasher");

    assert_equals(
        expected_hashers(hasher_class(
            SODIUM_PASSWORD_HASHER,
            php_array![8, 128 * 1024 * 1024],
        )),
        &hasher_factory_arguments(&container),
    );
}

pub fn testHashersWithArgon2i(loader: Loader) {
    // The oracle's PHP has libsodium with Argon2id.
    let container = loader.get_container("argon2i_hasher");

    assert_equals(
        expected_hashers(hasher_class(
            NATIVE_PASSWORD_HASHER,
            php_array![1, 262_144, Value::Null, PASSWORD_ARGON2I],
        )),
        &hasher_factory_arguments(&container),
    );
}

pub fn testMigratingHasher(loader: Loader) {
    let container = loader.get_container("migrating_hasher");

    assert_equals(
        expected_hashers(hasher_config(
            "argon2i",
            &php_array![
                "memory_cost" => 256,
                "time_cost" => 1,
                "migrate_from" => php_array!["bcrypt"],
            ],
        )),
        &hasher_factory_arguments(&container),
    );
}

pub fn testHashersWithBCrypt(loader: Loader) {
    let container = loader.get_container("bcrypt_hasher");

    assert_equals(
        expected_hashers(hasher_class(
            NATIVE_PASSWORD_HASHER,
            php_array![Value::Null, Value::Null, 15, PASSWORD_BCRYPT],
        )),
        &hasher_factory_arguments(&container),
    );
}

pub fn testUserCheckerConfig(loader: Loader) {
    assert_eq!(
        loader
            .get_container("container1")
            .get_alias("security.user_checker.with_user_checker")
            .unwrap()
            .id(),
        "app.user_checker"
    );
}

pub fn testUserCheckerConfigWithDefaultChecker(loader: Loader) {
    assert_eq!(
        loader
            .get_container("container1")
            .get_alias("security.user_checker.host")
            .unwrap()
            .id(),
        "security.user_checker"
    );
}

pub fn testUserCheckerConfigWithNoCheckers(loader: Loader) {
    assert_eq!(
        loader
            .get_container("container1")
            .get_alias("security.user_checker.secure")
            .unwrap()
            .id(),
        "security.user_checker"
    );
}

pub fn testUserPasswordHasherCommandIsRegistered(loader: Loader) {
    assert!(
        loader
            .get_container("remember_me_options")
            .has("security.command.user_password_hash")
    );
}

pub fn testDefaultAccessDecisionManagerStrategyIsAffirmative(loader: Loader) {
    let container = loader.get_container("access_decision_manager_default_strategy");

    assert_equals(
        Definition::new(Some(AFFIRMATIVE_STRATEGY), php_array![false]).to_value(),
        &container
            .get_definition("security.access.decision_manager")
            .unwrap()
            .argument(1)
            .unwrap(),
    );
}

pub fn testCustomAccessDecisionManagerService(loader: Loader) {
    let container = loader.get_container("access_decision_manager_service");

    assert_eq!(
        container
            .get_alias("security.access.decision_manager")
            .unwrap()
            .id(),
        "app.access_decision_manager",
        "The custom access decision manager service is aliased"
    );
}

pub fn testAccessDecisionManagerServiceAndStrategyCannotBeUsedAtTheSameTime(loader: Loader) {
    assert_invalid_configuration(
        loader,
        "access_decision_manager_service_and_strategy",
        "Invalid configuration for path \"security.access_decision_manager\": \"strategy\" and \"service\" cannot be used together.",
    );
}

pub fn testAccessDecisionManagerOptionsAreNotOverriddenByImplicitStrategy(loader: Loader) {
    let container = loader.get_container("access_decision_manager_customized_config");

    let access_decision_manager_definition = container
        .get_definition("security.access.decision_manager")
        .unwrap();

    assert_equals(
        Definition::new(Some(AFFIRMATIVE_STRATEGY), php_array![true]).to_value(),
        &access_decision_manager_definition.argument(1).unwrap(),
    );
}

pub fn testAccessDecisionManagerWithStrategyService(loader: Loader) {
    let container = loader.get_container("access_decision_manager_strategy_service");

    let access_decision_manager_definition = container
        .get_definition("security.access.decision_manager")
        .unwrap();

    assert_eq!(
        access_decision_manager_definition.class().as_deref(),
        Some(ACCESS_DECISION_MANAGER)
    );
    assert_equals(
        reference("app.custom_access_decision_strategy"),
        &access_decision_manager_definition.argument(1).unwrap(),
    );
}

pub fn testFirewallUndefinedUserProvider(loader: Loader) {
    assert_invalid_configuration(
        loader,
        "firewall_undefined_provider",
        "Invalid firewall \"main\": user provider \"undefined\" not found.",
    );
}

pub fn testFirewallListenerUndefinedProvider(loader: Loader) {
    assert_invalid_configuration(
        loader,
        "listener_undefined_provider",
        "Invalid firewall \"main\": user provider \"undefined\" not found.",
    );
}

pub fn testFirewallWithUserProvider(loader: Loader) {
    let container = loader.get_container("firewall_provider");

    assert!(container.has("security.user.provider.concrete.with-dash"));
}

pub fn testFirewallListenerWithProvider(loader: Loader) {
    loader.get_container("listener_provider");
}

pub fn testFirewallLogoutClearSiteData(loader: Loader) {
    let container = loader.get_container("logout_clear_site_data");
    let clear_site_data_config = at(
        &container
            .get_definition("security.firewall.map.config.main")
            .unwrap()
            .argument(12)
            .unwrap(),
        "clear_site_data",
    );
    assert_eq!(
        clear_site_data_config,
        Value::Array(php_array!["cookies", "executionContexts"])
    );
}

pub fn testFirewallPatterns(loader: Loader) {
    let container = loader.get_container("firewall_patterns");
    let chain_request_matcher_id = reference_id(&at(
        &Value::Array(iterator_values(
            &container
                .get_definition("security.firewall.map")
                .unwrap()
                .argument(1)
                .unwrap(),
        )),
        "security.firewall.map.context.no_security",
    ));
    let request_matcher_id = reference_id(&at(
        &container
            .get_definition(&chain_request_matcher_id)
            .unwrap()
            .argument(0)
            .unwrap(),
        0_i64,
    ));

    assert_eq!(
        container
            .get_definition(&request_matcher_id)
            .unwrap()
            .argument(0)
            .unwrap(),
        Value::from("(?:^/register$|^/documentation$)")
    );
}

pub fn testAccessTokenOidc(loader: Loader) {
    let container = loader.get_container("access_token_oidc");

    assert!(container.has_definition("security.authenticator.access_token.firewall1"));
    assert!(container.has_definition("security.access_token_handler.firewall1"));

    let def = container
        .get_definition("security.access_token_handler.firewall1")
        .unwrap();
    assert_eq!(def.argument(2).unwrap(), Value::from("audience"));
    assert_eq!(
        def.argument(3).unwrap(),
        Value::Array(php_array!["https://www.example.com"])
    );
    assert_eq!(def.argument(4).unwrap(), Value::from("sub"));
}

pub fn testAccessTokenOidcWithEncryption(loader: Loader) {
    let container = loader.get_container("access_token_oidc_encryption");

    assert!(container.has_definition("security.authenticator.access_token.firewall1"));
    assert!(container.has_definition("security.access_token_handler.firewall1"));

    let def = container
        .get_definition("security.access_token_handler.firewall1")
        .unwrap();
    let algorithms = Definition::from_value(&def.argument(0).unwrap())
        .unwrap()
        .argument(0)
        .unwrap();
    assert_eq!(algorithms, Value::Array(php_array!["RS256"]));
}

pub fn testAccessTokenOidcUserInfoWithDiscovery(loader: Loader) {
    let container = loader.get_container("access_token_oidc_user_info_discovery");

    assert!(container.has_definition("security.authenticator.access_token.firewall1"));
    assert!(container.has_definition("security.access_token_handler.firewall1"));
}
