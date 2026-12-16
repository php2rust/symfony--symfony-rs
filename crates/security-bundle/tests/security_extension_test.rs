//! Port of `Tests/DependencyInjection/SecurityExtensionTest.php`.
//!
//! The containers know the classes PHP declares (`passes_recorded`).
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/SecurityExtensionTest.php

use std::sync::Arc;

use php_value::array::Key;
use php_value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::argument::{IteratorArgument, ServiceClosureArgument};
use symfony_dependency_injection::compiler::{
    DecoratorServicePass, Pass, ResolveChildDefinitionsPass, ResolveReferencesToAliasesPass,
};
use symfony_dependency_injection::kernel::bundle_interface::BundleInterface;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{ContainerBuilder, Definition, Error};
use symfony_http_foundation::request_matcher::path_request_matcher::PathRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_security_bundle::SecurityBundle;
use symfony_security_bundle::dependency_injection::security::factory::{
    AuthenticatorFactoryInterface, Authenticators,
};
use symfony_security_bundle::dependency_injection::security::user_provider::UserProviderFactoryInterface;
use symfony_security_bundle::dependency_injection::security_extension::SecurityExtension;
use symfony_security_bundle::services::object::ServiceObject;

/// `InvalidConfigurationException::class`.
const INVALID_CONFIGURATION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";

/// `getRawContainer()`: the container and its `security` extension.
fn get_raw_container() -> (ContainerBuilder, Arc<SecurityExtension>) {
    let mut container = crate::passes_recorded::container();
    container.set_parameter("kernel.debug", false).unwrap();

    let security = Arc::new(SecurityExtension::new());
    container.register_extension(Arc::clone(&security) as _);

    let config = container.get_compiler_pass_config();
    config.set_optimization_passes(vec![Pass::new(ResolveChildDefinitionsPass::new())]);
    config.set_removing_passes(Vec::new());
    config.set_after_removing_passes(Vec::new());

    // $bundle->build($container): the factories go to the extension.
    SecurityBundle::add_factories(&security);
    SecurityBundle::new().build(&mut container).unwrap();

    (container, security)
}

/// `getRawContainer()` with `loadFromExtension('security', $config)`.
fn load(config: PhpArray) -> ContainerBuilder {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension("security", Some(config))
        .unwrap();
    container
}

/// `$container->compile()`, then the compiled container.
fn compiled(config: PhpArray) -> ContainerBuilder {
    let mut container = load(config);
    container.compile(false).unwrap();
    container
}

/// `expectException(InvalidConfigurationException::class)` and
/// `expectExceptionMessage($message)` on `$container->compile()`.
fn assert_compile_fails(config: PhpArray, message: &str) {
    let mut container = load(config);
    let error: Error = container.compile(false).unwrap_err();
    assert_eq!(error.class(), INVALID_CONFIGURATION, "{}", error.message());
    assert!(error.message().contains(message), "{}", error.message());
}

fn default_provider() -> PhpArray {
    php_array!["default" => php_array!["id" => "foo"]]
}

fn two_providers() -> PhpArray {
    php_array![
        "first" => php_array!["id" => "foo"],
        "second" => php_array!["id" => "bar"],
    ]
}

#[test]
fn testLdapAndNonLdapVariantsOfTheSameAuthenticatorCanShareAFirewall() {
    const LDAP: &str = "Symfony\\Component\\Ldap\\Ldap";
    let (mut container, _) = get_raw_container();
    container
        .register(LDAP, Some(LDAP))
        .unwrap()
        .add_tag("ldap", PhpArray::new());
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => default_provider(),
                "firewalls" => php_array![
                    "main" => php_array![
                        "entry_point" => "form_login",
                        "form_login" => php_array!["check_path" => "/login_check"],
                        "form_login_ldap" => php_array!["service" => LDAP, "check_path" => "/login_check_ldap"],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();

    let check_path = |definition: &Definition| {
        let Value::Array(options) = definition.argument(4).unwrap() else {
            panic!("argument 4 is not an array");
        };
        options.get(&Key::from("check_path")).cloned().unwrap()
    };

    let plain = container
        .get_definition("security.authenticator.form_login.main")
        .unwrap();
    assert_eq!(check_path(&plain), Value::from("/login_check"));

    let decorated = container
        .get_definition("security.authenticator.form_login_ldap.main")
        .unwrap()
        .argument(0)
        .unwrap();
    assert_eq!(
        reference_id(&decorated),
        "security.authenticator.form_login_ldap.main.inner"
    );
    assert_eq!(
        check_path(&container.get_definition(&reference_id(&decorated)).unwrap()),
        Value::from("/login_check_ldap")
    );
}

#[test]
fn testAttributeExpressionLanguagesAreLazy() {
    let container = compiled(php_array![
        "firewalls" => php_array!["main" => php_array!["security" => false]],
    ]);

    assert!(
        container
            .get_definition("security.is_granted_attribute_expression_language")
            .unwrap()
            .is_lazy()
    );
    assert!(
        container
            .get_definition("security.is_csrf_token_valid_attribute_expression_language")
            .unwrap()
            .is_lazy()
    );
}

#[test]
fn testInvalidCheckPath() {
    assert_compile_fails(
        php_array![
            "providers" => default_provider(),
            "firewalls" => php_array!["some_firewall" => php_array![
                "pattern" => "/secured_area/.*",
                "form_login" => php_array!["check_path" => "/some_area/login_check"],
            ]],
        ],
        "The check_path \"/some_area/login_check\" for login method \"form_login\" is not matched by the firewall pattern \"/secured_area/.*\".",
    );
}

#[test]
fn testDisableRoleHierarchyVoter() {
    let container = compiled(php_array![
        "providers" => default_provider(),
        "role_hierarchy" => Value::Null,
        "firewalls" => php_array!["some_firewall" => php_array![
            "pattern" => "/.*",
            "http_basic" => Value::Null,
        ]],
    ]);

    assert!(!container.has_definition("security.access.role_hierarchy_voter"));
}

#[test]
fn testSwitchUserNotStatelessOnStatelessFirewall() {
    let container = compiled(php_array![
        "providers" => default_provider(),
        "firewalls" => php_array!["some_firewall" => php_array![
            "stateless" => true,
            "http_basic" => Value::Null,
            "switch_user" => true,
        ]],
    ]);

    assert_eq!(
        container
            .get_definition("security.authentication.switchuser_listener.some_firewall")
            .unwrap()
            .argument(9)
            .unwrap(),
        Value::Bool(true)
    );
}

#[test]
fn testRoleHierarchyDumpCommandIsRegisteredWithRoleHierarchy() {
    let container = compiled(php_array![
        "role_hierarchy" => php_array![
            "ROLE_ADMIN" => php_array!["ROLE_USER"],
            "ROLE_SUPER_ADMIN" => php_array!["ROLE_ADMIN", "ROLE_ALLOWED_TO_SWITCH"],
        ],
        "firewalls" => php_array!["some_firewall" => PhpArray::new()],
    ]);

    assert!(container.has_definition("security.command.role_hierarchy_dump"));
}

#[test]
fn testPerListenerProvider() {
    compiled(php_array![
        "providers" => two_providers(),
        "firewalls" => php_array!["default" => php_array![
            "http_basic" => php_array!["provider" => "second"],
        ]],
    ]);
}

#[test]
fn testMissingProviderForListener() {
    assert_compile_fails(
        php_array![
            "providers" => two_providers(),
            "firewalls" => php_array!["ambiguous" => php_array![
                "http_basic" => true,
                "form_login" => php_array!["provider" => "second"],
            ]],
        ],
        "Not configuring explicitly the provider for the \"http_basic\" authenticator on \"ambiguous\" firewall is ambiguous as there is more than one registered provider. Set the \"provider\" key to one of the configured providers, even if your custom authenticators don't use it.",
    );
}

#[test]
fn testPerListenerProviderWithRememberMeAndAnonymous() {
    compiled(php_array![
        "providers" => two_providers(),
        "firewalls" => php_array!["default" => php_array![
            "form_login" => php_array!["provider" => "second"],
            "remember_me" => PhpArray::new(),
        ]],
    ]);
}

#[test]
fn testRemovesExpressionCacheWarmerDefinitionIfNoExpressions() {
    let container = compiled(php_array![
        "providers" => default_provider(),
        "firewalls" => php_array!["some_firewall" => php_array![
            "pattern" => "/.*",
            "http_basic" => PhpArray::new(),
        ]],
    ]);

    assert!(!container.has_definition("security.cache_warmer.expression"));
}

#[test]
fn testRegisterTheUserProviderAlias() {
    let container = compiled(php_array![
        "providers" => default_provider(),
        "firewalls" => php_array!["some_firewall" => php_array![
            "pattern" => "/.*",
            "http_basic" => Value::Null,
        ]],
    ]);

    assert!(container.has_alias("Symfony\\Component\\Security\\Core\\User\\UserProviderInterface"));
}

#[test]
fn testDoNotRegisterTheUserProviderAliasWithMultipleProviders() {
    let container = compiled(php_array![
        "providers" => two_providers(),
        "firewalls" => php_array!["some_firewall" => php_array![
            "pattern" => "/.*",
            "http_basic" => php_array!["provider" => "second"],
        ]],
    ]);

    assert!(!container.has("Symfony\\Component\\Security\\Core\\User\\UserProviderInterface"));
}

/// `getRawContainer()` with services registered first.
fn load_with(services: &[(&str, &str)], config: PhpArray) -> ContainerBuilder {
    let (mut container, _) = get_raw_container();
    for (id, class) in services {
        container.register(id, Some(class)).unwrap();
    }
    container
        .load_from_extension("security", Some(config))
        .unwrap();
    container
}

fn remember_me_firewall(remember_me: PhpArray) -> PhpArray {
    php_array!["firewalls" => php_array!["default" => php_array!["remember_me" => remember_me]]]
}

fn compile(mut container: ContainerBuilder) -> ContainerBuilder {
    container.compile(false).unwrap();
    container
}

fn assert_fails(mut container: ContainerBuilder, message: &str) {
    let error: Error = container.compile(false).unwrap_err();
    assert_eq!(error.class(), INVALID_CONFIGURATION, "{}", error.message());
    assert!(error.message().contains(message), "{}", error.message());
}

#[rstest::rstest]
#[case::list(Value::Array(php_array!["127.0.0.1"]))]
#[case::string(Value::from("127.0.0.1"))]
#[case::commas(Value::from("127.0.0.1, 127.0.0.2"))]
#[case::cidrs(Value::from("127.0.0.1/8, 127.0.0.2/16"))]
#[case::list_of_commas(Value::Array(php_array!["127.0.0.1/8, 127.0.0.2/16"]))]
#[case::list_of_cidrs(Value::Array(php_array!["127.0.0.1/8", "127.0.0.2/16"]))]
fn testAcceptableAccessControlIps(#[case] ips: Value) {
    compiled(php_array![
        "providers" => default_provider(),
        "firewalls" => php_array!["some_firewall" => php_array![
            "pattern" => "/.*",
            "http_basic" => PhpArray::new(),
        ]],
        "access_control" => php_array![php_array![
            "ips" => ips,
            "path" => "/somewhere",
            "roles" => "IS_AUTHENTICATED_FULLY",
        ]],
    ]);
}

#[test]
fn testCustomRememberMeHandler() {
    let container = compile(load_with(
        &[("custom_remember_me", "stdClass")],
        remember_me_firewall(php_array!["service" => "custom_remember_me"]),
    ));

    let handler = container
        .get_definition("security.authenticator.remember_me_handler.default")
        .unwrap();
    assert_eq!(handler.class().as_deref(), Some("stdClass"));
    assert_eq!(
        handler.tag("security.remember_me_handler"),
        php_array![php_array!["firewall" => "default"]]
    );
}

#[test]
fn testSecretRememberMeHasher() {
    let container = compile(load_with(
        &[("custom_remember_me", "stdClass")],
        remember_me_firewall(php_array!["secret" => "very"]),
    ));

    let handler = container
        .get_definition("security.authenticator.remember_me_signature_hasher.default")
        .unwrap();
    assert_eq!(handler.argument(2).unwrap(), Value::from("very"));
}

#[test]
fn testRememberMeSignaturePropertiesDefaultToPassword() {
    let container = compiled(remember_me_firewall(php_array!["secret" => "very"]));

    let hasher = container
        .get_definition("security.authenticator.remember_me_signature_hasher.default")
        .unwrap();
    assert_eq!(
        hasher.argument(1).unwrap(),
        Value::Array(php_array!["password"])
    );
}

#[test]
fn testRememberMeSignaturePropertiesAreImplicitByDefaultWithATokenProvider() {
    let container = compile(load_with(
        &[("custom_token_provider", "stdClass")],
        remember_me_firewall(php_array!["token_provider" => "custom_token_provider"]),
    ));

    let handler = container
        .get_definition("security.authenticator.remember_me_handler.default")
        .unwrap();
    assert!(handler.argument(6).unwrap().is_null());
}

#[test]
fn testRememberMeSignaturePropertiesAreBoundToTokensWhenConfigured() {
    let container = compile(load_with(
        &[("custom_token_provider", "stdClass")],
        remember_me_firewall(php_array![
            "token_provider" => "custom_token_provider",
            "signature_properties" => php_array!["email", "password"],
        ]),
    ));

    let handler = container
        .get_definition("security.authenticator.remember_me_handler.default")
        .unwrap();
    assert_eq!(
        handler.argument(6).unwrap(),
        Value::Array(php_array!["email", "password"])
    );
}

#[test]
fn testRememberMeSignaturePropertiesCannotBeUsedWithACustomHandler() {
    assert_fails(
        load_with(
            &[("custom_remember_me", "stdClass")],
            remember_me_firewall(php_array![
                "service" => "custom_remember_me",
                "signature_properties" => php_array!["password"],
            ]),
        ),
        "You cannot use both \"service\" and \"signature_properties\" in \"security.firewalls.default.remember_me\" because the custom handler signs the cookies itself and the option would have no effect.",
    );
}

#[test]
fn testCustomRememberMeHandlerWithATokenProviderReportsTheTokenProviderConflict() {
    assert_fails(
        load_with(
            &[
                ("custom_remember_me", "stdClass"),
                ("custom_token_provider", "stdClass"),
            ],
            remember_me_firewall(php_array![
                "service" => "custom_remember_me",
                "token_provider" => "custom_token_provider",
                "signature_properties" => php_array!["password"],
            ]),
        ),
        "You cannot use both \"service\" and \"token_provider\" in \"security.firewalls.default.remember_me\".",
    );
}

#[test]
fn testRememberMeSignaturePropertiesCannotBeEmpty() {
    assert_compile_fails(
        remember_me_firewall(php_array!["signature_properties" => PhpArray::new()]),
        "The path \"security.firewalls.default.remember_me.signature_properties\" should have at least 1 element(s) defined.",
    );
}

#[test]
fn testSwitchUserWithSeveralDefinedProvidersButNoFirewallRootProviderConfigured() {
    let container = compiled(php_array![
        "providers" => two_providers(),
        "firewalls" => php_array!["foobar" => php_array![
            "switch_user" => php_array!["provider" => "second"],
        ]],
    ]);

    let argument = container
        .get_definition("security.authentication.switchuser_listener.foobar")
        .unwrap()
        .argument(1)
        .unwrap();
    assert_eq!(
        symfony_dependency_injection::reference::Reference::from_value(&argument)
            .map(|r| r.id().to_owned())
            .as_deref(),
        Some("security.user.provider.concrete.second")
    );
}

#[test]
fn testInvalidAccessControlWithEmptyRow() {
    assert_compile_fails(
        php_array![
            "providers" => default_provider(),
            "firewalls" => php_array!["some_firewall" => php_array![
                "pattern" => "/.*",
                "http_basic" => PhpArray::new(),
            ]],
            "access_control" => php_array![
                PhpArray::new(),
                php_array!["path" => "/admin", "roles" => "ROLE_ADMIN"],
            ],
        ],
        "One or more access control items are empty. Did you accidentally add lines only containing a \"-\" under \"security.access_control\"?",
    );
}

#[test]
fn testValidAccessControlWithEmptyRow() {
    compiled(php_array![
        "providers" => default_provider(),
        "firewalls" => php_array!["some_firewall" => php_array![
            "pattern" => "/.*",
            "http_basic" => PhpArray::new(),
        ]],
        "access_control" => php_array![
            php_array!["path" => "^/login"],
            php_array!["path" => "^/", "roles" => "ROLE_USER"],
        ],
    ]);
}

/// The `some_firewall` firewall with HTTP basic on `/.*`, the `default`
/// provider and the `access_control` rules.
fn access_control(rules: PhpArray) -> PhpArray {
    php_array![
        "providers" => default_provider(),
        "firewalls" => php_array!["some_firewall" => php_array![
            "pattern" => "/.*",
            "http_basic" => PhpArray::new(),
        ]],
        "access_control" => rules,
    ]
}

/// The arguments of the one `add()` call on `security.access_map`.
fn access_map_add_arguments(container: &ContainerBuilder) -> PhpArray {
    let calls = container
        .get_definition("security.access_map")
        .unwrap()
        .method_calls();
    assert_eq!(calls.len(), 1);
    let call = calls
        .get(&Key::from(0_i64))
        .unwrap()
        .clone()
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(
        call.get(&Key::from(0_i64)).unwrap().clone(),
        Value::from("add")
    );
    let arguments = call
        .get(&Key::from(1_i64))
        .unwrap()
        .clone()
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(arguments.len(), 3);
    arguments
}

/// `(string) $reference`.
fn reference_id(value: &Value) -> String {
    Reference::from_value(value).unwrap().id().to_owned()
}

#[test]
fn testRegisterRequestMatchersWithAllowIfExpression() {
    let raw_expression = "'foo' == 'bar' or 1 in [1, 3, 3]";
    let container = compiled(access_control(php_array![php_array![
        "path" => "/",
        "allow_if" => raw_expression,
    ]]));

    let arguments = access_map_add_arguments(&container);
    let expression_id = reference_id(
        arguments
            .get(&Key::from(1_i64))
            .unwrap()
            .as_array()
            .unwrap()
            .get(&Key::from(0_i64))
            .unwrap(),
    );
    assert!(container.has_definition(&expression_id));
    let expression = container.get_definition(&expression_id).unwrap();
    assert_eq!(
        expression.class().as_deref(),
        Some("Symfony\\Component\\ExpressionLanguage\\Expression")
    );
    assert_eq!(expression.argument(0).unwrap(), Value::from(raw_expression));

    assert!(container.has_definition("security.cache_warmer.expression"));
    let warmed = container
        .get_definition("security.cache_warmer.expression")
        .unwrap()
        .argument(0)
        .unwrap();
    let iterator = IteratorArgument::from_value(&warmed).unwrap();
    assert!(!iterator.is_tagged());
    // assertEquals(new IteratorArgument([new Reference($expressionId)])).
    let values = iterator.values();
    assert!(values.is_list());
    assert_eq!(
        values.values().map(reference_id).collect::<Vec<_>>(),
        [expression_id]
    );
}

/// `$container->set('My\Test\RequestMatcher', new PathRequestMatcher('/'))`.
fn with_request_matcher_service(config: PhpArray) -> ContainerBuilder {
    let (mut container, _) = get_raw_container();
    let request_matcher = ServiceObject::<dyn RequestMatcherInterface>::value(
        "Symfony\\Component\\HttpFoundation\\RequestMatcher\\PathRequestMatcher",
        &["Symfony\\Component\\HttpFoundation\\RequestMatcherInterface"],
        Arc::new(PathRequestMatcher::new("/")),
    );
    container
        .set(REQUEST_MATCHER_ID, Some(request_matcher))
        .unwrap();
    container
        .load_from_extension("security", Some(config))
        .unwrap();
    container
}

const REQUEST_MATCHER_ID: &str = "My\\Test\\RequestMatcher";

#[test]
fn testRegisterAccessControlWithSpecifiedRequestMatcherService() {
    let container = compile(with_request_matcher_service(access_control(php_array![
        php_array!["request_matcher" => REQUEST_MATCHER_ID]
    ])));

    let arguments = access_map_add_arguments(&container);
    assert_eq!(
        reference_id(&arguments.get(&Key::from(0_i64)).unwrap().clone()),
        REQUEST_MATCHER_ID
    );
}

#[rstest::rstest]
#[case::path(php_array!["path" => "^/url"])]
#[case::host(php_array!["host" => "example.com"])]
#[case::port(php_array!["port" => 80])]
#[case::methods(php_array!["methods" => php_array!["POST"]])]
#[case::ips(php_array!["ips" => php_array!["0.0.0.0"]])]
#[case::attributes(php_array!["attributes" => php_array!["_route" => "foo_route"]])]
#[case::route(php_array!["route" => "foo_route"])]
fn testRegisterAccessControlWithRequestMatcherAndAdditionalOptionsThrowsInvalidException(
    #[case] additional_constraints: PhpArray,
) {
    let mut rule = php_array!["request_matcher" => REQUEST_MATCHER_ID];
    for (key, value) in additional_constraints.iter() {
        rule.insert(key.clone(), value.clone());
    }
    assert_fails(
        with_request_matcher_service(access_control(php_array![rule])),
        "The \"request_matcher\" option should not be specified alongside other options. Consider integrating your constraints inside your RequestMatcher directly.",
    );
}

/// The `_route` the attributes request matcher of the one rule matches.
fn assert_attributes_request_matcher_route(container: &ContainerBuilder) {
    let arguments = access_map_add_arguments(container);
    let chain = container
        .get_definition(&reference_id(
            &arguments.get(&Key::from(0_i64)).unwrap().clone(),
        ))
        .unwrap();
    let matchers = chain.arguments().get(&Key::from(0_i64)).unwrap().clone();
    let attributes_request_matcher = container
        .get_definition(&reference_id(
            &matchers
                .as_array()
                .unwrap()
                .get(&Key::from(0_i64))
                .unwrap()
                .clone(),
        ))
        .unwrap();

    assert_eq!(attributes_request_matcher.arguments().len(), 1);
    let attributes = attributes_request_matcher.argument(0).unwrap();
    let attributes = attributes.as_array().unwrap();
    assert!(attributes.contains_key(&Key::from("_route")));
    assert_eq!(
        attributes.get(&Key::from("_route")),
        Some(&Value::from("foo_route"))
    );
}

#[test]
fn testRegisterAccessControlWithSpecifiedAttributes() {
    let container = compiled(access_control(php_array![php_array![
        "attributes" => php_array!["_route" => "foo_route"],
    ]]));

    assert_attributes_request_matcher_route(&container);
}

#[test]
fn testRegisterAccessControlWithSpecifiedRoute() {
    let container = compiled(access_control(php_array![
        php_array!["route" => "foo_route"]
    ]));

    assert_attributes_request_matcher_route(&container);
}

#[test]
fn testRegisterAccessControlWithSpecifiedAttributesThrowsException() {
    assert_compile_fails(
        access_control(php_array![php_array![
            "route" => "anything",
            "attributes" => php_array!["_route" => "foo_route"],
        ]]),
        "The \"route\" option should not be specified alongside \"attributes._route\" option. Use just one of the options.",
    );
}

/// `Fixtures\UserProvider\DummyProvider::class`.
const DUMMY_PROVIDER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\DependencyInjection\\Fixtures\\UserProvider\\DummyProvider";

/// Port of `Fixtures/UserProviderFactory/CustomProviderFactory.php`.
#[derive(Debug)]
struct CustomProviderFactory;

impl UserProviderFactoryInterface for CustomProviderFactory {
    fn create(
        &self,
        container: &mut ContainerBuilder,
        id: &str,
        config: &PhpArray,
    ) -> symfony_dependency_injection::Result<()> {
        let definition =
            container.set_definition(id, Definition::new(Some(DUMMY_PROVIDER), PhpArray::new()))?;
        definition.set_argument(
            "$foo",
            config
                .get(&Key::from("foo"))
                .cloned()
                .unwrap_or(Value::Null),
        );
        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "custom"
    }

    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        builder
            .children()
            .scalar_node("foo")?
            .default_value(Value::from("bar"))?;
        Ok(())
    }
}

/// Port of `Fixtures/UserProviderFactory/DummyProviderFactory.php`.
#[derive(Debug)]
struct DummyProviderFactory;

impl UserProviderFactoryInterface for DummyProviderFactory {
    fn create(
        &self,
        container: &mut ContainerBuilder,
        id: &str,
        _config: &PhpArray,
    ) -> symfony_dependency_injection::Result<()> {
        container.set_definition(id, Definition::new(Some(DUMMY_PROVIDER), PhpArray::new()))?;
        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "foo"
    }

    fn add_configuration(&self, _node: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        Ok(())
    }
}

/// `getRawContainer()` with `addUserProviderFactory($factory)` and the
/// configuration loaded.
fn with_user_provider_factory(
    factory: Arc<dyn UserProviderFactoryInterface>,
    config: PhpArray,
) -> ContainerBuilder {
    let (mut container, extension) = get_raw_container();
    extension.add_user_provider_factory(factory);
    container
        .load_from_extension("security", Some(config))
        .unwrap();
    container
}

fn my_app_provider(provider: PhpArray) -> PhpArray {
    php_array![
        "providers" => php_array!["my_app_provider" => provider],
        "firewalls" => php_array!["some_firewall" => php_array![
            "pattern" => "/.*",
            "http_basic" => PhpArray::new(),
        ]],
    ]
}

#[test]
fn testFirewallWithCustomUserProvider() {
    let container = compile(with_user_provider_factory(
        Arc::new(CustomProviderFactory),
        my_app_provider(php_array!["custom" => php_array!["foo" => "baz"]]),
    ));

    assert!(container.has_definition("security.user.provider.concrete.my_app_provider"));
    assert_eq!(
        container
            .get_definition("security.user.provider.concrete.my_app_provider")
            .unwrap()
            .argument("$foo")
            .unwrap(),
        Value::from("baz")
    );
}

#[test]
fn testFirewallWithInvalidUserProvider() {
    assert_fails(
        with_user_provider_factory(
            Arc::new(CustomProviderFactory),
            my_app_provider(php_array!["some_other" => php_array!["bar" => "baz"]]),
        ),
        "Unrecognized option \"some_other\" under \"security.providers.my_app_provider\". Available options are \"chain\", \"custom\", \"id\", \"ldap\", \"memory\".",
    );
}

#[test]
fn testFirewallWithInvalidUserProviderConfig() {
    assert_fails(
        with_user_provider_factory(
            Arc::new(CustomProviderFactory),
            my_app_provider(php_array!["custom" => php_array!["bar" => "baz"]]),
        ),
        "Unrecognized option \"bar\" under \"security.providers.my_app_provider.custom\". Available option is \"foo\".",
    );
}

#[test]
fn testFirewallWithUserProviderWithoutConfig() {
    let container = compile(with_user_provider_factory(
        Arc::new(DummyProviderFactory),
        php_array![
            "providers" => php_array![
                "my_app_provider" => php_array!["foo" => Value::Null],
                "my_other_app_provider" => php_array!["foo" => PhpArray::new()],
            ],
            "firewalls" => php_array!["some_firewall" => php_array![
                "pattern" => "/.*",
                "http_basic" => php_array!["provider" => "my_app_provider"],
            ]],
        ],
    ));

    assert!(container.has_definition("security.user.provider.concrete.my_app_provider"));
    assert!(container.has_definition("security.user.provider.concrete.my_other_app_provider"));
}

/// `TestAuthenticator::class`, declared by the recorder.
const TEST_AUTHENTICATOR: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\DependencyInjection\\TestAuthenticator";
/// `TestUserChecker::class`, declared by the recorder.
const TEST_USER_CHECKER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\DependencyInjection\\TestUserChecker";
const HTTP_BASIC_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\HttpBasicAuthenticator";
const PASSWORD_HASHER_INTERFACE: &str =
    "Symfony\\Component\\PasswordHasher\\PasswordHasherInterface";

/// `array_map('strval', $references)`.
fn reference_ids(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .values()
        .map(reference_id)
        .collect()
}

/// `$container->getDefinition($id)->getArgument(0)->getValues()` with
/// `array_map('strval', ...)`.
fn iterator_ids(container: &ContainerBuilder, id: &str) -> Vec<String> {
    let argument = container.get_definition(id).unwrap().argument(0).unwrap();
    IteratorArgument::from_value(&argument)
        .unwrap()
        .values()
        .values()
        .map(reference_id)
        .collect()
}

/// The `first` provider and the `main` firewall.
fn main_firewall(firewall: PhpArray) -> PhpArray {
    php_array![
        "providers" => php_array!["first" => php_array!["id" => "users"]],
        "firewalls" => php_array!["main" => firewall],
    ]
}

#[test]
fn testEntryPointRequired() {
    // more than one entry point available and not explicitly set
    assert_compile_fails(
        main_firewall(php_array!["http_basic" => true, "form_login" => true]),
        "Because you have multiple authenticators in firewall \"main\", you need to set the \"entry_point\" key to one of your authenticators (\"form_login\", \"http_basic\") or a service ID implementing",
    );
}

#[rstest::rstest]
#[case::one(
    php_array!["custom_authenticator" => TEST_AUTHENTICATOR],
    &[TEST_AUTHENTICATOR],
)]
#[case::many(
    php_array!["custom_authenticators" => php_array![TEST_AUTHENTICATOR, HTTP_BASIC_AUTHENTICATOR]],
    &[TEST_AUTHENTICATOR, HTTP_BASIC_AUTHENTICATOR],
)]
fn testConfigureCustomAuthenticator(
    #[case] firewall: PhpArray,
    #[case] expected_authenticators: &[&str],
) {
    let container = compile(load_with(
        &[(TEST_AUTHENTICATOR, TEST_AUTHENTICATOR)],
        main_firewall(firewall),
    ));

    assert_eq!(
        reference_ids(
            &container
                .get_definition("security.authenticator.manager.main")
                .unwrap()
                .argument(0)
                .unwrap()
        ),
        expected_authenticators
    );
}

#[test]
fn testCompilesWithoutSessionListenerWithStatelessFirewallWithAuthenticatorManager() {
    let firewall_id = "stateless_firewall";
    let container = compiled(
        php_array!["firewalls" => php_array![firewall_id => php_array![
            "pattern" => "/.*",
            "stateless" => true,
            "http_basic" => Value::Null,
        ]]],
    );

    assert!(!container.has(&format!("security.listener.session.{firewall_id}")));
}

#[test]
fn testCompilesWithSessionListenerWithStatefulllFirewallWithAuthenticatorManager() {
    let firewall_id = "statefull_firewall";
    let container = compiled(
        php_array!["firewalls" => php_array![firewall_id => php_array![
            "pattern" => "/.*",
            "stateless" => false,
            "http_basic" => Value::Null,
        ]]],
    );

    assert!(container.has(&format!("security.listener.session.{firewall_id}")));
}

#[test]
fn testFirewallsSharingAContextDispatchOnTheirOwnEventDispatcher() {
    let container = compiled(php_array!["firewalls" => php_array![
        "admin" => php_array![
            "pattern" => "^/admin",
            "context" => "shared",
            "http_basic" => true,
        ],
        "main" => php_array![
            "pattern" => "/.*",
            "context" => "shared",
            "http_basic" => true,
        ],
    ]]);

    let mut response_listeners = 0;
    for firewall_name in ["admin", "main"] {
        let context_listeners: Vec<String> = iterator_ids(
            &container,
            &format!("security.firewall.map.context.{firewall_name}"),
        )
        .into_iter()
        .filter(|id| id.starts_with("security.context_listener."))
        .collect();
        assert_eq!(context_listeners.len(), 1);

        let context_listener = container.get_definition(&context_listeners[0]).unwrap();
        assert_eq!(
            reference_id(&context_listener.argument(4).unwrap()),
            format!("security.event_dispatcher.{firewall_name}")
        );

        for tag in context_listener.tag("kernel.event_listener").values() {
            let event = tag.as_array().unwrap().get(&Key::from("event")).cloned();
            if event == Some(Value::from("kernel.response")) {
                response_listeners += 1;
            }
        }
    }

    assert_eq!(response_listeners, 1);
}

#[rstest::rstest]
#[case::default(
    PhpArray::new(),
    "Symfony\\Component\\Security\\Core\\User\\InMemoryUserChecker"
)]
#[case::custom(php_array!["user_checker" => TEST_USER_CHECKER], TEST_USER_CHECKER)]
fn testUserCheckerWithAuthenticatorManager(
    #[case] config: PhpArray,
    #[case] expected_user_checker_class: &str,
) {
    let mut firewall = php_array!["pattern" => "/.*", "http_basic" => true];
    for (key, value) in config.iter() {
        firewall.insert(key.clone(), value.clone());
    }
    let container = compile(load_with(
        &[(TEST_USER_CHECKER, TEST_USER_CHECKER)],
        php_array!["firewalls" => php_array!["main" => firewall]],
    ));

    let user_checker_id = reference_id(
        &container
            .get_definition("security.listener.user_checker.main")
            .unwrap()
            .argument(0)
            .unwrap(),
    );
    assert!(container.has(&user_checker_id));
    assert_eq!(
        container
            .find_definition(&user_checker_id)
            .unwrap()
            .class()
            .as_deref(),
        Some(expected_user_checker_class)
    );
}

/// Port of `TestFirewallListenerFactory`.
#[derive(Debug)]
struct TestFirewallListenerFactory;

impl AuthenticatorFactoryInterface for TestFirewallListenerFactory {
    fn get_priority(&self) -> i64 {
        0
    }

    fn get_key(&self) -> &'static str {
        "custom_listener"
    }

    fn add_configuration(&self, _builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        Ok(())
    }

    fn create_authenticator(
        &self,
        _container: &mut ContainerBuilder,
        _firewall_name: &str,
        _config: &PhpArray,
        _user_provider_id: Option<&str>,
    ) -> symfony_dependency_injection::Result<Authenticators> {
        Ok(Authenticators::One("test_authenticator_id".to_owned()))
    }

    fn create_listeners(
        &self,
        container: &mut ContainerBuilder,
        _firewall_name: &str,
        _config: &PhpArray,
    ) -> Option<symfony_dependency_injection::Result<Vec<String>>> {
        Some(
            container
                .register("custom_firewall_listener_id", Some("stdClass"))
                .map(|_| vec!["custom_firewall_listener_id".to_owned()]),
        )
    }
}

#[test]
fn testConfigureCustomFirewallListener() {
    let (mut container, extension) = get_raw_container();
    extension.add_authenticator_factory(Arc::new(TestFirewallListenerFactory));
    container
        .load_from_extension(
            "security",
            Some(php_array!["firewalls" => php_array!["main" => php_array![
                "entry_point" => "form_login",
                "custom_listener" => true,
            ]]]),
        )
        .unwrap();
    let container = compile(container);

    let firewall_listeners = iterator_ids(&container, "security.firewall.map.context.main");
    assert!(firewall_listeners.contains(&"custom_firewall_listener_id".to_owned()));
}

fn logout_firewall(clear_site_data: PhpArray) -> PhpArray {
    php_array!["firewalls" => php_array!["logout_firewall" => php_array![
        "logout" => php_array!["clear_site_data" => clear_site_data],
    ]]]
}

#[test]
fn testClearSiteDataLogoutListenerEnabled() {
    let container = compiled(logout_firewall(php_array!["*"]));

    let id = "security.logout.listener.clear_site_data.logout_firewall";
    assert!(container.has(id));
    assert_eq!(
        container.get_definition(id).unwrap().argument(0).unwrap(),
        Value::Array(php_array!["*"])
    );
}

#[test]
fn testClearSiteDataLogoutListenerDisabled() {
    let container = compiled(logout_firewall(PhpArray::new()));

    assert!(!container.has("security.logout.listener.clear_site_data.logout_firewall"));
}

#[test]
fn testNothingDoneWithEmptyConfiguration() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", None).unwrap();

    assert_fails(
        container,
        "The SecurityBundle is enabled but is not configured. Please define your settings for the \"security\" config section.",
    );
}

#[test]
fn testCustomHasherWithMigrateFrom() {
    let container = compiled(php_array![
        "password_hashers" => php_array![
            "legacy" => "md5",
            TEST_USER_CHECKER => php_array![
                "id" => "App\\Security\\CustomHasher",
                "migrate_from" => "legacy",
            ],
        ],
        "firewalls" => php_array!["main" => php_array![
            "entry_point" => "form_login",
            "http_basic" => true,
        ]],
    ]);

    let hashers_map = container
        .get_definition("security.password_hasher_factory")
        .unwrap()
        .argument(0)
        .unwrap();
    let hashers_map = hashers_map.as_array().unwrap();
    assert!(hashers_map.contains_key(&Key::from(TEST_USER_CHECKER)));
    let hasher = hashers_map
        .get(&Key::from(TEST_USER_CHECKER))
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(
        hasher.keys().cloned().collect::<Vec<_>>(),
        [Key::from("instance"), Key::from("migrate_from")]
    );
    assert_eq!(
        reference_id(hasher.get(&Key::from("instance")).unwrap()),
        "App\\Security\\CustomHasher"
    );
    assert_eq!(
        hasher.get(&Key::from("migrate_from")),
        Some(&Value::Array(php_array!["legacy"]))
    );

    let legacy_alias = format!("{PASSWORD_HASHER_INTERFACE} $legacy");
    assert!(container.has_alias(&legacy_alias));
    let definition = container
        .get_definition(&container.get_alias(&legacy_alias).unwrap().id())
        .unwrap();
    assert_eq!(
        definition.class().as_deref(),
        Some(PASSWORD_HASHER_INTERFACE)
    );

    assert!(!container.has_alias(&format!(
        "{PASSWORD_HASHER_INTERFACE} $symfonyBundleSecurityBundleTestsDependencyInjectionTestUserChecker"
    )));
    assert!(!container.has_alias(&format!(
        ".{PASSWORD_HASHER_INTERFACE} ${TEST_USER_CHECKER}"
    )));
}

#[test]
fn testAuthenticatorsDecoration() {
    let (mut container, _) = get_raw_container();
    container.set_parameter("kernel.debug", true).unwrap();
    container
        .get_compiler_pass_config()
        .set_optimization_passes(vec![
            Pass::new(ResolveChildDefinitionsPass::new()),
            Pass::new(DecoratorServicePass::new()),
            Pass::new(ResolveReferencesToAliasesPass::new()),
        ]);
    container
        .register(TEST_AUTHENTICATOR, Some(TEST_AUTHENTICATOR))
        .unwrap();
    container
        .load_from_extension(
            "security",
            Some(php_array!["firewalls" => php_array!["main" => php_array![
                "custom_authenticator" => TEST_AUTHENTICATOR,
            ]]]),
        )
        .unwrap();
    let container = compile(container);

    let manager_authenticators = reference_ids(
        &container
            .get_definition("security.authenticator.manager.main")
            .unwrap()
            .argument(0)
            .unwrap(),
    );
    assert_eq!(manager_authenticators.len(), 1);
    assert_eq!(
        manager_authenticators[0],
        format!("debug.{TEST_AUTHENTICATOR}"),
        "AuthenticatorManager must be injected traceable authenticators in debug mode."
    );

    assert!(
        container.has_definition(TEST_AUTHENTICATOR),
        "Original authenticator must still exist in the container so it can be used outside of the AuthenticatorManager’s context."
    );

    let locators = container
        .get_definition("security.helper")
        .unwrap()
        .argument(1)
        .unwrap();
    let locator_id = reference_id(
        locators
            .as_array()
            .unwrap()
            .get(&Key::from("main"))
            .unwrap(),
    );
    let authenticator_map = container
        .get_definition(&locator_id)
        .unwrap()
        .argument(0)
        .unwrap();
    let authenticator_map = authenticator_map.as_array().unwrap();
    assert!(
        authenticator_map.contains_key(&Key::from(TEST_AUTHENTICATOR)),
        "When programmatically authenticating a user, authenticators’ name must be their original ID."
    );
    let closure = ServiceClosureArgument::from_value(
        authenticator_map
            .get(&Key::from(TEST_AUTHENTICATOR))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        reference_id(closure.values().values().next().unwrap()),
        TEST_AUTHENTICATOR,
        "When programmatically authenticating a user, original authenticators must be used."
    );
}
