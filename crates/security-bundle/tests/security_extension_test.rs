//! Port of `Tests/DependencyInjection/SecurityExtensionTest.php`.
//!
//! The containers know the classes PHP declares (`passes_recorded`).
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/SecurityExtensionTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::SecurityBundle;
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::{
    AuthenticatorFactoryInterface, Authenticators,
};
use php2rs_rustfony_security_bundle::dependency_injection::security::user_provider::UserProviderFactoryInterface;
use php2rs_rustfony_security_bundle::dependency_injection::security_extension::SecurityExtension;
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ArrayNodeDefinition;
use symfony_dependency_injection::argument::{IteratorArgument, ServiceClosureArgument};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    AutowirePass, DecoratorServicePass, Pass, PassType, ResolveChildDefinitionsPass,
    ResolveReferencesToAliasesPass, ValidateEnvPlaceholdersPass,
};
use symfony_dependency_injection::container_builder::{EnvFormat, GlobalsEnvVarResolver};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::bundle_interface::BundleInterface;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::service_object::ServiceObject as ContainerObject;
use symfony_dependency_injection::{Alias, ContainerBuilder, Definition, Error, InvalidBehavior};
use symfony_expression_language::expression::Expression;
use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory};
use symfony_http_client::response::json_mock_response::JsonMockResponse;
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher::path_request_matcher::PathRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use symfony_http_kernel::event::{ControllerArgumentsEvent, ControllerEvent, ExpressionEvaluator};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, AuthorizationCheckerObject,
};
use symfony_security_core::authorization::expression_language::Evaluate;
use symfony_security_core::authorization::voter::VoterInterface as _;
use symfony_security_core::authorization::voter::expression_voter::ExpressionVoter;
use symfony_security_core::exception::Error as SecurityError;
use symfony_security_http::oidc::{OidcDiscovery, OidcDiscoveryOptions};

use crate::definitions::{
    INVALID_CONFIGURATION_EXCEPTION, assert_fails as assert_throws, at, definition, id, item, norm,
    text, union, values,
};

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
    assert_eq!(
        handler.argument(2).unwrap(),
        Value::Array(php_array!["very"])
    );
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

    assert!(!container.has_definition("security.cache_warmer.expression"));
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
        "Unrecognized option \"some_other\" under \"security.providers.my_app_provider\". Available options are \"chain\", \"custom\", \"id\", \"ldap\", \"memory\", \"oidc\".",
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

#[test]
fn testFormPasswordHasherListenerIsReset() {
    let container = compiled(php_array![
        "firewalls" => php_array!["main" => php_array!["security" => false]],
    ]);

    assert_eq!(
        container
            .get_definition("form.listener.password_hasher")
            .unwrap()
            .tag("kernel.reset"),
        php_array![php_array!["method" => "reset", "on_invalid" => "ignore"]]
    );
}

/// The two providers and the `main` firewall, with remember-me unless it
/// has it, and the test authenticator.
fn remember_me_with_providers(mut firewall: PhpArray) -> ContainerBuilder {
    firewall.union(&php_array!["remember_me" => php_array!["secret" => "baz"]]);
    load_with(
        &[(TEST_AUTHENTICATOR, TEST_AUTHENTICATOR)],
        php_array![
            "providers" => two_providers(),
            "firewalls" => php_array!["main" => firewall],
        ],
    )
}

/// `['provider' => $name]`.
fn provider(name: &str) -> PhpArray {
    php_array!["provider" => name]
}

#[rstest::rstest]
#[case::provider_of_the_firewall(
    php_array!["provider" => "first", "form_login" => Value::Null],
    "foo",
)]
#[case::provider_of_the_authenticator(
    php_array!["provider" => "first", "form_login" => provider("second")],
    "bar",
)]
#[case::provider_of_the_authenticator_with_login_throttling(
    php_array![
        "provider" => "first",
        "form_login" => provider("second"),
        "login_throttling" => php_array!["limiter" => "app.limiter"],
    ],
    "bar",
)]
#[case::another_provider_for_http_basic(
    php_array!["entry_point" => "form_login", "form_login" => provider("second"), "http_basic" => provider("first")],
    "bar",
)]
#[case::another_provider_for_x509(
    php_array!["entry_point" => "form_login", "form_login" => provider("second"), "x509" => provider("first")],
    "bar",
)]
#[case::another_provider_for_remote_user(
    php_array!["entry_point" => "form_login", "form_login" => provider("second"), "remote_user" => provider("first")],
    "bar",
)]
#[case::custom_authenticator(
    php_array!["provider" => "second", "custom_authenticators" => php_array![TEST_AUTHENTICATOR]],
    "bar",
)]
#[case::custom_authenticator_and_form_login(
    php_array![
        "provider" => "second",
        "entry_point" => "form_login",
        "form_login" => Value::Null,
        "custom_authenticators" => php_array![TEST_AUTHENTICATOR],
    ],
    "bar",
)]
#[case::no_authenticator_that_supports_remember_me(
    php_array!["provider" => "second", "http_basic" => provider("first")],
    "bar",
)]
#[case::user_providers_option(
    php_array![
        "form_login" => provider("first"),
        "remember_me" => php_array!["secret" => "baz", "user_providers" => php_array!["second"]],
    ],
    "foo",
)]
fn testRememberMeUsesTheProviderOfTheAuthenticatorsThatSupportIt(
    #[case] firewall: PhpArray,
    #[case] expected_provider: &str,
) {
    let container = compile(remember_me_with_providers(firewall));

    assert_eq!(
        reference_id(
            &container
                .get_definition("security.authenticator.remember_me_handler.main")
                .unwrap()
                .argument(1)
                .unwrap()
        ),
        expected_provider
    );
}

/// The `login_link` options of `provideRememberMeConfigsWithDifferentProviders()`.
fn login_link() -> PhpArray {
    php_array!["check_route" => "login_check", "signature_properties" => php_array!["id"]]
}

#[rstest::rstest]
#[case::form_login_and_login_link(
    php_array![
        "entry_point" => "form_login",
        "form_login" => provider("first"),
        "login_link" => { let mut link = login_link(); link.union(&provider("second")); link },
    ],
    "Remember-me on firewall \"main\" needs the \"login_link\", \"form_login\" authenticators to use the same user provider.",
)]
#[case::form_login_and_json_login(
    php_array!["form_login" => provider("first"), "json_login" => provider("second")],
    "Remember-me on firewall \"main\" needs the \"form_login\", \"json_login\" authenticators to use the same user provider.",
)]
#[case::form_login_and_json_login_ldap(
    php_array![
        "entry_point" => "form_login",
        "form_login" => provider("first"),
        "json_login_ldap" => php_array!["provider" => "second", "service" => "app.ldap"],
    ],
    "Remember-me on firewall \"main\" needs the \"form_login\", \"json_login_ldap\" authenticators to use the same user provider.",
)]
#[case::form_login_and_the_provider_of_the_firewall_for_login_link(
    php_array![
        "provider" => "second",
        "entry_point" => "form_login",
        "form_login" => provider("first"),
        "login_link" => login_link(),
    ],
    "Remember-me on firewall \"main\" needs the \"login_link\", \"form_login\" authenticators to use the same user provider.",
)]
#[case::form_login_and_the_provider_of_the_firewall_for_custom_authenticators(
    php_array![
        "provider" => "second",
        "entry_point" => "form_login",
        "form_login" => provider("first"),
        "custom_authenticators" => php_array![TEST_AUTHENTICATOR],
    ],
    "Remember-me on firewall \"main\" needs the \"custom_authenticators\", \"form_login\" authenticators to use the same user provider.",
)]
fn testRememberMeRejectsDifferentProvidersForTheAuthenticatorsThatSupportIt(
    #[case] firewall: PhpArray,
    #[case] expected_message: &str,
) {
    assert_fails(remember_me_with_providers(firewall), expected_message);
}

#[rstest::rstest]
#[case::bool_false(Value::Bool(false), "false")]
#[case::bool_true(Value::Bool(true), "true")]
#[case::int_0(Value::Int(0), "0")]
#[case::string_0(Value::from("0"), "0")]
#[case::parameter(Value::from("%closed%"), "false")]
fn testFalsyAllowIfIsKeptAsAnExpression(
    #[case] allow_if: Value,
    #[case] expected_expression: &str,
) {
    let mut container = load(access_control(php_array![php_array![
        "path" => "/",
        "allow_if" => allow_if,
    ]]));
    container.set_parameter("closed", false).unwrap();
    let container = compile(container);

    let arguments = access_map_add_arguments(&container);
    let attributes = reference_ids(arguments.get(&Key::from(1_i64)).unwrap());
    assert_eq!(attributes.len(), 1);
    assert_eq!(
        container
            .get_definition(&attributes[0])
            .unwrap()
            .argument(0)
            .unwrap(),
        Value::from(expected_expression)
    );
}

/// `createRequestMatcher($container, $reference)`.
fn create_request_matcher(
    container: &ContainerBuilder,
    reference: &Value,
) -> Arc<dyn RequestMatcherInterface> {
    let definition = container.get_definition(&reference_id(reference)).unwrap();
    let argument = definition.argument(0).unwrap();
    let class = definition.class().unwrap();
    match class.rsplit('\\').next().unwrap() {
        "ChainRequestMatcher" => Arc::new(ChainRequestMatcher::new(
            argument
                .as_array()
                .unwrap()
                .values()
                .map(|child| create_request_matcher(container, child)),
        )),
        "PathRequestMatcher" => Arc::new(PathRequestMatcher::new(
            argument
                .to_php_string()
                .unwrap()
                .to_string_lossy()
                .as_bytes(),
        )),
        "MethodRequestMatcher" => {
            let methods = argument.as_array().unwrap().values();
            Arc::new(MethodRequestMatcher::new(methods.map(|method| {
                method
                    .to_php_string()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })))
        }
        other => panic!("the request matcher {other}"),
    }
}

/// `$matcher->matches(Request::create($path, $method))`.
fn matches(matcher: &Arc<dyn RequestMatcherInterface>, path: &str, method: &str) -> bool {
    let request = Request::create_with(
        path,
        Create {
            method: Some(method.into()),
            ..Create::default()
        },
    );
    matcher.matches(&mut request.unwrap()).unwrap()
}

#[test]
fn testAccessControlRuleRestrictedToGetAppliesToHeadRequests() {
    let container = compiled(php_array![
        "providers" => default_provider(),
        "firewalls" => php_array!["main" => php_array!["pattern" => "^/", "http_basic" => PhpArray::new()]],
        "access_control" => php_array![
            php_array!["path" => "^/admin", "roles" => "ROLE_ADMIN", "methods" => php_array!["GET"]],
            php_array!["path" => "^/upload", "roles" => "ROLE_USER", "methods" => php_array!["POST"]],
        ],
    ]);

    let calls = container
        .get_definition("security.access_map")
        .unwrap()
        .method_calls();
    let matchers: Vec<_> = calls
        .values()
        .map(|call| {
            let arguments = call.as_array().unwrap().get(&Key::Int(1)).unwrap();
            let matcher = arguments.as_array().unwrap().get(&Key::Int(0)).unwrap();
            create_request_matcher(&container, matcher)
        })
        .collect();
    let [admin, upload] = matchers.as_slice() else {
        panic!("{} rules", matchers.len());
    };
    assert!(matches(admin, "/admin", "GET"));
    assert!(matches(admin, "/admin", "HEAD"));
    assert!(!matches(upload, "/upload", "HEAD"));
    assert!(matches(upload, "/upload", "POST"));
}

#[test]
fn testFirewallRestrictedToMethodsOnly() {
    let container = compiled(php_array![
        "providers" => default_provider(),
        "firewalls" => php_array![
            "preflight" => php_array!["methods" => php_array!["OPTIONS"], "security" => false],
            "main" => php_array!["http_basic" => PhpArray::new()],
        ],
    ]);

    let map = container
        .get_definition("security.firewall.map")
        .unwrap()
        .argument(1)
        .unwrap();
    let map = IteratorArgument::from_value(&map).unwrap().values();
    let context = |name: &str| {
        map.get(&Key::from(format!("security.firewall.map.context.{name}")))
            .unwrap()
    };
    assert!(context("main").is_null());

    let matcher = create_request_matcher(&container, context("preflight"));
    assert!(matches(&matcher, "/api", "OPTIONS"));
    assert!(!matches(&matcher, "/api", "GET"));
    assert!(!matches(&matcher, "/api", "POST"));
}

#[test]
fn testRememberMeCookieIsClearedByTheFirewallsOfItsContext() {
    let container = compiled(php_array![
        "providers" => default_provider(),
        "firewalls" => php_array![
            "admin" => php_array![
                "pattern" => "^/admin",
                "context" => "shared",
                "http_basic" => PhpArray::new(),
                "logout" => php_array!["path" => "/admin/logout"],
            ],
            "api" => php_array![
                "pattern" => "^/api",
                "context" => "shared",
                "stateless" => true,
                "http_basic" => PhpArray::new(),
            ],
            "public" => php_array!["pattern" => "^/public", "context" => "shared", "security" => false],
            "other" => php_array![
                "pattern" => "^/other",
                "form_login" => php_array!["check_path" => "/other/login_check"],
                "remember_me" => php_array!["secret" => "very"],
            ],
            "main" => php_array![
                "context" => "shared",
                "form_login" => PhpArray::new(),
                "remember_me" => php_array!["secret" => "very"],
            ],
        ],
    ]);

    let tags = |name: &str| {
        container
            .get_definition(&format!("security.listener.remember_me.{name}"))
            .unwrap()
            .tag("kernel.event_listener")
    };
    assert_eq!(
        tags("main"),
        php_array![
            php_array![
                "dispatcher" => "security.event_dispatcher.admin",
                "event" => "Symfony\\Component\\Security\\Http\\Event\\LogoutEvent",
                "method" => "clearCookie",
            ],
            php_array![
                "dispatcher" => "security.event_dispatcher.admin",
                "event" => "Symfony\\Component\\Security\\Http\\Event\\TokenDeauthenticatedEvent",
                "method" => "clearCookie",
            ],
        ]
    );
    assert_eq!(tags("other"), PhpArray::new());
}

/// `TestRememberMeHandler::class`, declared by the recorder.
const TEST_REMEMBER_ME_HANDLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\DependencyInjection\\TestRememberMeHandler";

/// A container whose `custom_remember_me` is a `TestRememberMeHandler` with
/// a user provider and a request stack, and `remember_me` on the `default`
/// firewall.
fn load_custom_remember_me(remember_me: &PhpArray) -> (ContainerBuilder, Definition) {
    let mut container = load(remember_me_firewall(remember_me.clone()));
    let definition = container
        .register("custom_remember_me", Some(TEST_REMEMBER_ME_HANDLER))
        .unwrap();
    definition.set_arguments(php_array![
        Reference::new("user_provider"),
        Reference::new("request_stack"),
    ]);
    (container, definition)
}

/// An option of the remember-me handler of the `default` firewall, from
/// its argument `key`.
fn handler_option(container: &ContainerBuilder, key: &Key, option: &str) -> Value {
    let arguments = container
        .get_definition("security.authenticator.remember_me_handler.default")
        .unwrap()
        .arguments();
    let options = arguments.get(key).unwrap().as_array().unwrap();
    options.get(&Key::from(option)).unwrap().clone()
}

#[test]
fn testCustomRememberMeHandlerGetsTheOptionsOfTheFirewall() {
    let (container, _) = load_custom_remember_me(&php_array![
        "secret" => "very",
        "service" => "custom_remember_me",
        "name" => "MYCOOKIE",
        "lifetime" => 3600_i64,
        "secure" => true,
        "samesite" => "strict",
    ]);
    let container = compile(container);

    let option = |name: &str| handler_option(&container, &Key::Int(2), name);
    assert_eq!(option("name"), Value::from("MYCOOKIE"));
    assert_eq!(option("lifetime"), Value::Int(3600));
    assert_eq!(option("secure"), Value::Bool(true));
    assert_eq!(option("samesite"), Value::from("strict"));
    let own = container.get_definition("custom_remember_me").unwrap();
    assert_eq!(own.arguments().get(&Key::Int(2)), None);
}

#[test]
fn testCustomRememberMeHandlerKeepsItsOwnOptions() {
    let (container, definition) = load_custom_remember_me(&php_array![
        "secret" => "very",
        "service" => "custom_remember_me",
        "lifetime" => 3600_i64,
        "secure" => true,
    ]);
    definition.set_argument("$options", php_array!["lifetime" => 60_i64]);
    let container = compile(container);

    let option = |name: &str| handler_option(&container, &Key::from("$options"), name);
    assert_eq!(option("lifetime"), Value::Int(60));
    assert_eq!(option("secure"), Value::Bool(true));
}

#[test]
fn testAutowiredCustomRememberMeHandlerKeepsTheDefaultValueOfItsOptions() {
    const HANDLER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\DependencyInjection\\TestRememberMeHandlerWithDefaultOptions";
    const USER_PROVIDER: &str = "Symfony\\Component\\Security\\Core\\User\\InMemoryUserProvider";
    const REQUEST_STACK: &str = "Symfony\\Component\\HttpFoundation\\RequestStack";
    const NULL_LOGGER: &str = "Psr\\Log\\NullLogger";

    let mut container = load(remember_me_firewall(php_array![
        "secret" => "very",
        "service" => "custom_remember_me",
        "secure" => true,
    ]));
    // The constructors: the handler keeps its options.
    let mut constructors = ClassRegistry::new();
    for class in [USER_PROVIDER, REQUEST_STACK, NULL_LOGGER] {
        constructors.add_class(
            ClassMetadata::class(class)
                .with_constructor(move |_| Ok(ContainerObject::new(class).into_value())),
        );
    }
    constructors.add_class(ClassMetadata::class(HANDLER).with_constructor(|arguments| {
        let options = arguments
            .get(&Key::Int(2))
            .or_else(|| arguments.get(&Key::from("options")))
            .cloned()
            .unwrap_or_default();
        Ok(ContainerObject::new(HANDLER)
            .method("getOptions", move |_, _| Ok(options.clone()))
            .into_value())
    }));
    let mut classes = (*container.class_registry()).clone();
    classes.adopt_implementations(&constructors);
    container.set_class_registry(Arc::new(classes));
    container
        .add_compiler_pass(Pass::new(AutowirePass::new(true)), PassType::Optimize, 1)
        .unwrap();

    for (id, class, alias) in [
        (
            "test.user_provider",
            USER_PROVIDER,
            "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface",
        ),
        ("request_stack", REQUEST_STACK, REQUEST_STACK),
        ("logger", NULL_LOGGER, "Psr\\Log\\LoggerInterface"),
    ] {
        container.register(id, Some(class)).unwrap();
        container.set_alias(alias, id).unwrap();
    }
    container
        .register("custom_remember_me", Some(HANDLER))
        .unwrap()
        .set_autowired(true);
    container
        .set_alias(
            "test.remember_me_handler",
            Alias::new("security.authenticator.remember_me_handler.default", true),
        )
        .unwrap();
    container.compile(false).unwrap();

    let handler = container
        .get("test.remember_me_handler", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let options = handler
        .as_object()
        .and_then(|handler| handler.call_method("getOptions", &[]))
        .unwrap()
        .unwrap();
    let options = options.as_array().unwrap();
    assert_eq!(options.get(&Key::from("lifetime")), Some(&Value::Int(60)));
    assert_eq!(options.get(&Key::from("secure")), Some(&Value::Bool(true)));
}

#[test]
fn testRememberMeSignaturesAreBoundToTheUserProvider() {
    let container = compiled(php_array![
        "providers" => two_providers(),
        "firewalls" => php_array!["main" => php_array![
            "provider" => "second",
            "form_login" => Value::Null,
            "remember_me" => php_array!["secret" => "very"],
        ]],
    ]);

    let arguments = container
        .get_definition("security.authenticator.remember_me_signature_hasher.main")
        .unwrap()
        .arguments();
    assert_eq!(
        arguments.get(&Key::from("$purpose")),
        Some(&Value::from("remember_me:bar"))
    );
    assert_eq!(
        arguments
            .keys()
            .filter(|key| matches!(key, Key::Int(_)))
            .count(),
        6
    );
}

#[rstest::rstest]
#[case::one_provider(php_array!["first" => php_array!["id" => "foo"]], Value::Null)]
#[case::several_providers(two_providers(), Value::from("foo"))]
fn testPersistentRememberMeTokensAreBoundToTheUserProviderWhenThereAreSeveral(
    #[case] providers: PhpArray,
    #[case] expected_realm: Value,
) {
    let container = compile(load_with(
        &[("token_provider", "stdClass")],
        php_array![
            "providers" => providers,
            "firewalls" => php_array!["main" => php_array![
                "provider" => "first",
                "form_login" => Value::Null,
                "remember_me" => php_array!["token_provider" => "token_provider"],
            ]],
        ],
    ));

    assert_eq!(
        container
            .get_definition("security.authenticator.remember_me_handler.main")
            .unwrap()
            .argument(8)
            .unwrap(),
        expected_realm
    );
}

#[rstest::rstest]
#[case::one_provider(php_array!["first" => php_array!["id" => "foo"]], "login_link")]
#[case::several_providers(two_providers(), "login_link:foo")]
fn testLoginLinkSignaturesAreBoundToTheUserProviderWhenThereAreSeveral(
    #[case] providers: PhpArray,
    #[case] expected_purpose: &str,
) {
    let container = compile(load_with(
        &[("cache.app", "stdClass")],
        php_array![
            "providers" => providers,
            "firewalls" => php_array!["main" => php_array![
                "provider" => "first",
                "login_link" => php_array![
                    "check_route" => "login_check",
                    "signature_properties" => php_array!["id"],
                ],
            ]],
        ],
    ));

    let arguments = container
        .get_definition("security.authenticator.login_link_signature_hasher.main")
        .unwrap()
        .arguments();
    assert_eq!(
        arguments
            .get(&Key::from("$purpose"))
            .or_else(|| arguments.get(&Key::Int(5))),
        Some(&Value::from(expected_purpose))
    );
}

#[test]
fn testRememberMeTokenVerifierUsesTheAppCache() {
    let container = compile(load_with(
        &[("cache.app", "stdClass")],
        php_array![
            "providers" => php_array!["default" => php_array!["id" => "foo"]],
            "firewalls" => php_array!["main" => php_array![
                "form_login" => Value::Null,
                "remember_me" => php_array!["secret" => "baz"],
            ]],
        ],
    ));

    assert_eq!(
        container
            .get_definition("cache.security_token_verifier")
            .unwrap()
            .class(),
        Some("stdClass".to_owned())
    );
}

#[test]
fn testSessionIsMigratedOnLogoutWhenItIsNotInvalidated() {
    let firewall = |name: &str, options: PhpArray| {
        let mut logout = php_array!["path" => format!("/{name}/logout")];
        let mut firewall = php_array![
            "pattern" => format!("^/{name}"),
            "http_basic" => PhpArray::new(),
        ];
        for (key, value) in &options {
            if *key == Key::from("invalidate_session") {
                logout.insert(key.clone(), value.clone());
            } else {
                firewall.insert(key.clone(), value.clone());
            }
        }
        firewall.insert("logout", Value::Array(logout));
        firewall
    };
    let container = compile(load_with(
        &[],
        php_array![
            "providers" => php_array!["default" => php_array!["id" => "foo"]],
            "firewalls" => php_array![
                "invalidated" => firewall("invalidated", PhpArray::new()),
                "migrated" => firewall("migrated", php_array!["invalidate_session" => false]),
                "stateless" => firewall(
                    "stateless",
                    php_array!["stateless" => true, "invalidate_session" => false],
                ),
            ],
        ],
    ));
    let listener = |firewall: &str| {
        container
            .get_definition(&format!("security.logout.listener.session.{firewall}"))
            .unwrap()
    };

    assert_eq!(listener("invalidated").arguments(), PhpArray::new());
    assert_eq!(listener("migrated").arguments(), php_array![false]);
    assert_eq!(
        listener("migrated").tag("kernel.event_subscriber"),
        php_array![php_array!["dispatcher" => "security.event_dispatcher.migrated"]]
    );
    assert!(!container.has_definition("security.logout.listener.session.stateless"));
}

#[test]
fn testLoginThrottlingListenerKnowsWhetherItsFirewallIsStateless() {
    let throttling = || php_array!["limiter" => "app.rate_limiter"];
    let container = compile(load_with(
        &[(
            "app.rate_limiter",
            "Symfony\\Component\\HttpFoundation\\RateLimiter\\RequestRateLimiterInterface",
        )],
        php_array!["firewalls" => php_array![
            "api" => php_array![
                "pattern" => "^/api",
                "stateless" => true,
                "http_basic" => true,
                "login_throttling" => throttling(),
            ],
            "main" => php_array![
                "pattern" => "/.*",
                "http_basic" => true,
                "login_throttling" => throttling(),
            ],
        ]],
    ));

    for (firewall, stateless) in [("api", true), ("main", false)] {
        assert_eq!(
            container
                .get_definition(&format!("security.listener.login_throttling.{firewall}"))
                .unwrap()
                .argument(3)
                .unwrap(),
            Value::Bool(stateless)
        );
    }
}

const OIDC_SIGNING_KEY: &str = "{\"kty\":\"EC\",\"crv\":\"P-256\",\"x\":\"0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4\",\"y\":\"KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo\",\"d\":\"iA_TV2zvftni_9aFAQwFO_9aypfJFCSpcCyevDvz220\"}";

const CHECK_REFRESHED_USER_EVENT: &str =
    "Symfony\\Component\\Security\\Http\\Event\\CheckRefreshedUserEvent";
const CLIENT_SECRET_BASIC: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\ClientSecretBasic";
const CLIENT_SECRET_JWT: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\ClientSecretJwt";
const FIREWALL: &str = "Symfony\\Component\\Security\\Http\\Firewall";
const FIREWALL_CONTEXT: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallContext";
const IN_MEMORY_USER: &str = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser";
const IN_MEMORY_USER_CHECKER: &str =
    "Symfony\\Component\\Security\\Core\\User\\InMemoryUserChecker";
const IS_CSRF_TOKEN_VALID: &str = "Symfony\\Component\\Security\\Http\\Attribute\\IsCsrfTokenValid";
const IS_GRANTED: &str = "Symfony\\Component\\Security\\Http\\Attribute\\IsGranted";
const JWK: &str = "Jose\\Component\\Core\\JWK";
const LDAP: &str = "Symfony\\Component\\Ldap\\Ldap";
const MOCK_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\MockHttpClient";
const NO_CLIENT_AUTHENTICATION: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\NoClientAuthentication";
const OIDC_CLIENT: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcClient";
const OIDC_SIGNATURE_VERIFIER: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcSignatureVerifier";
const PASSWORD_AUTHENTICATED_USER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\PasswordAuthenticatedUserInterface";
const PRIVATE_KEY_JWT: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\PrivateKeyJwt";
const REDIRECT_AUTHENTICATION_ENTRY_POINT: &str =
    "Symfony\\Component\\Security\\Http\\EntryPoint\\RedirectAuthenticationEntryPoint";
const SECURITY_ROUTE_LOADER: &str = "Symfony\\Bundle\\SecurityBundle\\Routing\\SecurityRouteLoader";
const SELF_SIGNED_TLS_CLIENT_AUTH: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\SelfSignedTlsClientAuth";
const TEST_BROWSER_ACCESS_TOKEN_AUTHENTICATOR: &str =
    "Symfony\\Bundle\\SecurityBundle\\Security\\TestBrowserAccessTokenAuthenticator";
const TLS_CLIENT_AUTH: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\TlsClientAuth";

/// The anonymous expression languages of the tests: `evaluate()` keeps the
/// names of the variables it is given.
#[derive(Default)]
struct VariablesRecorder(Mutex<PhpArray>);

impl VariablesRecorder {
    fn record(&self, values: &PhpArray) {
        *self.0.lock().unwrap() = PhpArray::list(values.keys().map(Key::to_value));
    }

    fn variables(&self) -> PhpArray {
        self.0.lock().unwrap().clone()
    }
}

impl ExpressionEvaluator for VariablesRecorder {
    fn evaluate(&self, _: &Expression, values: &PhpArray) -> Result<Value, Throwable> {
        self.record(values);
        Ok(Value::Null)
    }
}

impl Evaluate for VariablesRecorder {
    fn evaluate(
        &self,
        _: &Expression,
        values: &PhpArray,
    ) -> Result<Value, symfony_expression_language::Error> {
        self.record(values);
        Ok(Value::Bool(true))
    }
}

/// `createStub(AuthorizationCheckerInterface::class)`.
struct StubAuthorizationChecker;

impl AuthorizationCheckerInterface for StubAuthorizationChecker {
    fn is_granted(
        &self,
        _: &Value,
        _: &Value,
        _: Option<&mut AccessDecision>,
    ) -> Result<bool, SecurityError> {
        Ok(false)
    }
}

/// `createStub(HttpKernelInterface::class)`.
struct StubHttpKernel;

impl HttpKernelInterface for StubHttpKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        unreachable!("the stub is not called")
    }
}

/// `new ControllerArgumentsEvent(.., static fn () => null, [], new Request(), MAIN_REQUEST)`.
fn controller_arguments_event() -> ControllerArgumentsEvent {
    let kernel: KernelRef = Arc::new(StubHttpKernel);
    let request = RequestHandle::new(Request::default());
    let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Null))).with_callable(
        php2rs_compatibility_tools::value::object::Closure::object(|_| Value::Null),
    );
    let event = ControllerEvent::new(
        Arc::clone(&kernel),
        controller,
        request.clone(),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );
    ControllerArgumentsEvent::new(
        kernel,
        event,
        Vec::new(),
        request,
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    )
}

/// Port of `TestEntityProviderFactory`.
#[derive(Debug)]
struct TestEntityProviderFactory;

impl UserProviderFactoryInterface for TestEntityProviderFactory {
    fn create(
        &self,
        container: &mut ContainerBuilder,
        id: &str,
        _config: &PhpArray,
    ) -> symfony_dependency_injection::Result<()> {
        container.register(
            id,
            Some("Symfony\\Component\\Security\\Core\\User\\UserProviderInterface"),
        )?;
        Ok(())
    }

    fn get_key(&self) -> &'static str {
        "entity"
    }

    fn add_configuration(&self, builder: &ArrayNodeDefinition) -> Result<(), ConfigError> {
        builder.children().scalar_node("class")?.is_required()?;
        Ok(())
    }
}

/// `$_ENV[$name] = $value`, for the container's env vars.
fn set_env(container: &mut ContainerBuilder, name: &str, value: &str) {
    let mut globals = symfony_dotenv::Globals::new();
    globals.env.insert(name, Value::from(value));
    container.set_env_var_resolver(Arc::new(GlobalsEnvVarResolver(Arc::new(Mutex::new(
        globals,
    )))));
}

/// The anonymous `framework` extension of `getPasswordHashersMap()`.
#[derive(Debug)]
struct FrameworkConfiguration;

impl ExtensionInterface for FrameworkConfiguration {
    fn class(&self) -> &'static str {
        "Extension@anonymous"
    }

    fn load(
        &self,
        _configs: &[Value],
        _container: &mut ContainerBuilder,
    ) -> symfony_dependency_injection::Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        "framework".to_owned()
    }
}

/// `getPasswordHashersMap($frameworkConfigs, $passwordHashers)`.
fn get_password_hashers_map(
    framework_configs: &PhpArray,
    password_hashers: PhpArray,
    env: &str,
) -> Value {
    let (mut container, _) = get_raw_container();
    set_env(&mut container, "FRAMEWORK_TEST", env);
    container.set_parameter("app.test", true).unwrap();
    container.register_extension(Arc::new(FrameworkConfiguration));
    for config in framework_configs.values() {
        container
            .load_from_extension("framework", config.as_array().cloned())
            .unwrap();
    }
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "password_hashers" => password_hashers,
                "firewalls" => php_array!["main" => php_array!["http_basic" => true]],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();

    container
        .get_definition("security.password_hasher_factory")
        .unwrap()
        .argument(0)
        .unwrap()
}

#[test]
fn testExpressionLanguagesOfControllerAttributesAreTagged() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "firewalls" => php_array!["main" => php_array!["security" => false]],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        at(
            &item(
                &container
                    .get_definition("security.expression_language")
                    .unwrap()
                    .tag("expression_language.compiled"),
                0
            ),
            "attributes"
        ),
        Value::Array(php_array![IS_GRANTED => php_array!["attribute"]])
    );
    let expression_language = VariablesRecorder::default();
    controller_arguments_event()
        .evaluate(&Expression::object("true"), Some(&expression_language))
        .unwrap();
    let variables = expression_language.variables();
    assert_eq!(
        container
            .get_definition("security.is_granted_attribute_expression_language")
            .unwrap()
            .tag("expression_language.compiled"),
        php_array![
            php_array!["attributes" => php_array![IS_GRANTED => php_array!["subject"]], "variables" => variables.clone()]
        ]
    );
    assert_eq!(
        container
            .get_definition("security.is_csrf_token_valid_attribute_expression_language")
            .unwrap()
            .tag("expression_language.compiled"),
        php_array![
            php_array!["attributes" => php_array![IS_CSRF_TOKEN_VALID => php_array!["id"]], "variables" => variables]
        ]
    );
}

#[test]
fn testAccessControlExpressionsAreCompiled() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "firewalls" => php_array!["main" => php_array!["security" => false]],
                "access_control" => php_array![
                    php_array!["path" => "^/admin", "allow_if" => "is_granted(\"ROLE_ADMIN\")"],
                    php_array!["path" => "^/api", "allow_if" => "request.isSecure()"],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    let tags = container
        .get_definition("security.expression_language")
        .unwrap()
        .tag("expression_language.compiled");
    assert_eq!(tags.len(), 1);
    assert_eq!(
        at(&item(&tags, 0), "attributes"),
        Value::Array(php_array![IS_GRANTED => php_array!["attribute"]])
    );
    assert_eq!(
        at(&item(&tags, 0), "expressions"),
        Value::Array(php_array![
            "is_granted(\"ROLE_ADMIN\")",
            "request.isSecure()"
        ])
    );
    assert_eq!(
        at(&item(&tags, 0), "source"),
        Value::from("security.access_control")
    );
    let expression_language = Arc::new(VariablesRecorder::default());
    ExpressionVoter::new(
        Arc::clone(&expression_language) as _,
        Some(ContainerObject::new("AuthenticationTrustResolver").into_value()),
        AuthorizationCheckerObject::value(
            "MockObject_AuthorizationCheckerInterface",
            Arc::new(StubAuthorizationChecker),
        ),
        None,
    )
    .vote(
        &NullToken::new_ref(),
        &RequestObject::value(Handle::new(Request::default())),
        &[Expression::object("true")],
        None,
    )
    .unwrap();
    let sorted = |variables: &PhpArray| {
        let mut names: Vec<String> = variables.values().map(text).collect();
        names.sort();
        names
    };
    assert_eq!(
        sorted(at(&item(&tags, 0), "variables").as_array().unwrap()),
        sorted(&expression_language.variables())
    );
}

#[test]
fn testLdapUsersOnlyReachesTheLdapAuthenticator() {
    let (mut container, _) = get_raw_container();
    container
        .register("Symfony\\Component\\Ldap\\Ldap", Some(LDAP))
        .unwrap()
        .add_tag("ldap", PhpArray::new());
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["default" => php_array!["id" => "foo"]],
                "firewalls" => php_array![
                    "main" => php_array![
                        "form_login_ldap" => php_array![
                            "service" => "Symfony\\Component\\Ldap\\Ldap",
                            "ldap_users_only" => true,
                        ],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.form_login_ldap.main")
            .unwrap()
            .arguments()
            .get(&Key::from("$ldapUsersOnly"))
            .cloned(),
        Some(Value::Bool(true))
    );
}

#[test]
fn testLdapUsersOnlyIsSetPerAuthenticator() {
    let (mut container, _) = get_raw_container();
    container
        .register("Symfony\\Component\\Ldap\\Ldap", Some(LDAP))
        .unwrap()
        .add_tag("ldap", PhpArray::new());
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["default" => php_array!["id" => "foo"]],
    "firewalls" => php_array![
        "main" => php_array![
            "entry_point" => "http_basic_ldap",
            "form_login_ldap" => php_array![
                "service" => "Symfony\\Component\\Ldap\\Ldap",
                "ldap_users_only" => true,
            ],
            "http_basic_ldap" => php_array!["service" => "Symfony\\Component\\Ldap\\Ldap"],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.form_login_ldap.main")
            .unwrap()
            .arguments()
            .get(&Key::from("$ldapUsersOnly"))
            .cloned(),
        Some(Value::Bool(true))
    );
    assert!(
        container
            .get_definition("security.authenticator.http_basic_ldap.main")
            .unwrap()
            .arguments()
            .get(&Key::from("$ldapUsersOnly"))
            .cloned()
            .is_none_or(|v| v == Value::Bool(false))
    );
}

#[test]
fn testLdapUsersOnlyIsRejectedWithoutAnLdapUserProvider() {
    let (mut container, _) = get_raw_container();
    container
        .register("Symfony\\Component\\Ldap\\Ldap", Some(LDAP))
        .unwrap()
        .add_tag("ldap", PhpArray::new());
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array![
        "default" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
    ],
    "firewalls" => php_array![
        "main" => php_array![
            "form_login_ldap" => php_array![
                "service" => "Symfony\\Component\\Ldap\\Ldap",
                "ldap_users_only" => true,
            ],
        ],
    ],
])).unwrap();
    assert_throws(
        || {
            container.compile(false)?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "Using \"ldap_users_only\" on the \"main\" firewall requires a ",
            "user provider that returns ",
            "\"Symfony\\Component\\Ldap\\Security\\LdapUser\" instances, but ",
            "none of the providers it uses does."
        ),
    );
}

#[test]
fn testEntryPointPathIsWiredToTheFirewall() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array![
        "default" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
    ],
    "firewalls" => php_array![
        "main" => php_array![
            "form_login" => true,
            "http_basic" => true,
            "entry_point_path" => "app_login",
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    let entry_point_id = "security.authentication.redirect_entry_point.main";
    assert_eq!(
        container
            .get_definition(entry_point_id)
            .unwrap()
            .class()
            .as_deref(),
        Some(REDIRECT_AUTHENTICATION_ENTRY_POINT)
    );
    assert_eq!(
        container
            .get_definition(entry_point_id)
            .unwrap()
            .argument(1)
            .unwrap(),
        Value::from("app_login")
    );
    assert_eq!(
        id(&container
            .get_definition("security.exception_listener.main")
            .unwrap()
            .argument(4)
            .unwrap()),
        entry_point_id
    );
    assert_eq!(
        container
            .get_definition("security.firewall.map.config.main")
            .unwrap()
            .argument(7)
            .unwrap(),
        Value::from(entry_point_id)
    );
}

#[test]
fn testEntryPointPathIsWiredToAFirewallWithoutAuthenticators() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array![
        "default" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
    ],
    "firewalls" => php_array!["main" => php_array!["entry_point_path" => "/login"]],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.exception_listener.main")
            .unwrap()
            .argument(4)
            .unwrap()),
        "security.authentication.redirect_entry_point.main"
    );
}

#[test]
fn testReAuthenticationEntryPointIsWiredToTheExceptionListener() {
    let (mut container, _) = get_raw_container();
    container
        .register("app.confirm_password", Some("stdClass"))
        .unwrap();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array![
        "default" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
    ],
    "firewalls" => php_array![
        "main" => php_array![
            "form_login" => true,
            "re_authentication_entry_point" => "app.confirm_password",
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.exception_listener.main")
            .unwrap()
            .argument(9)
            .unwrap()),
        "app.confirm_password"
    );
}

#[test]
fn testReAuthenticationEntryPointAcceptsAnAuthenticatorKey() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array![
        "default" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
    ],
    "firewalls" => php_array![
        "main" => php_array![
            "form_login" => true,
            "http_basic" => true,
            "entry_point" => "http_basic",
            "re_authentication_entry_point" => "form_login",
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.exception_listener.main")
            .unwrap()
            .argument(9)
            .unwrap()),
        "security.authenticator.form_login.main"
    );
}

#[test]
fn testTheFirewallAliasIsDeprecated() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array![
        "default" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
    ],
    "firewalls" => php_array!["main" => php_array!["form_login" => true]],
])).unwrap();
    container.compile(false).unwrap();
    assert!(container.get_alias(FIREWALL).unwrap().is_deprecated());
}

#[test]
fn testTheAuthenticationLifetimesArePassedToTheTrustResolver() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "recent_authentication_lifetime" => 600,
    "very_recent_authentication_lifetime" => 60,
    "providers" => php_array![
        "default" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
    ],
    "firewalls" => php_array!["main" => php_array!["form_login" => true]],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        container
            .get_parameter("security.recent_authentication_lifetime")
            .unwrap(),
        Value::from(600)
    );
    assert_eq!(
        container
            .get_parameter("security.very_recent_authentication_lifetime")
            .unwrap(),
        Value::from(60)
    );
    assert_eq!(
        container
            .get_definition("security.authentication.trust_resolver")
            .unwrap()
            .argument(0)
            .unwrap(),
        Value::from("%security.recent_authentication_lifetime%")
    );
    assert_eq!(
        container
            .get_definition("security.authentication.trust_resolver")
            .unwrap()
            .argument(1)
            .unwrap(),
        Value::from("%security.very_recent_authentication_lifetime%")
    );
}

#[rstest]
#[case::case_1("recent_authentication_lifetime")]
#[case::case_2("very_recent_authentication_lifetime")]
fn testRecentAuthenticationLifetimesMustBePositive(#[case] option: &str) {
    assert_throws(
        || {
            let (mut container, _) = get_raw_container();
            container.load_from_extension("security", Some(php_array![
    option => 0,
    "providers" => php_array![
        "default" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
    ],
    "firewalls" => php_array!["main" => php_array!["form_login" => true]],
]))?;
            container.compile(false)?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "",
    );
}

#[test]
fn testReAuthenticationEntryPointIsRefusedOnAStatelessFirewall() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array![
        "default" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
    ],
    "firewalls" => php_array![
        "api" => php_array![
            "stateless" => true,
            "http_basic" => true,
            "re_authentication_entry_point" => "http_basic",
        ],
    ],
])).unwrap();
    assert_throws(
        || {
            container.compile(false)?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The \"re_authentication_entry_point\" option cannot be used on ",
            "the stateless firewall \"api\""
        ),
    );
}

#[test]
fn testLdapUsersOnlyIsAcceptedWithAnLdapLegInAChainProvider() {
    let (mut container, _) = get_raw_container();
    container
        .register("Symfony\\Component\\Ldap\\Ldap", Some(LDAP))
        .unwrap()
        .add_tag("ldap", PhpArray::new());
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array![
        "local" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
        "directory" => php_array![
            "ldap" => php_array![
                "service" => "Symfony\\Component\\Ldap\\Ldap",
                "base_dn" => "dc=example,dc=com",
            ],
        ],
        "chain" => php_array![
            "chain" => php_array!["providers" => php_array!["local", "directory"]],
        ],
    ],
    "firewalls" => php_array![
        "main" => php_array![
            "provider" => "chain",
            "form_login_ldap" => php_array![
                "service" => "Symfony\\Component\\Ldap\\Ldap",
                "ldap_users_only" => true,
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.form_login_ldap.main")
            .unwrap()
            .arguments()
            .get(&Key::from("$ldapUsersOnly"))
            .cloned(),
        Some(Value::Bool(true))
    );
}

#[test]
fn testLdapUsersOnlyDefaultsToCheckingEveryUser() {
    let (mut container, _) = get_raw_container();
    container
        .register("Symfony\\Component\\Ldap\\Ldap", Some(LDAP))
        .unwrap()
        .add_tag("ldap", PhpArray::new());
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["default" => php_array!["id" => "foo"]],
    "firewalls" => php_array![
        "main" => php_array![
            "form_login_ldap" => php_array!["service" => "Symfony\\Component\\Ldap\\Ldap"],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert!(
        container
            .get_definition("security.authenticator.form_login_ldap.main")
            .unwrap()
            .arguments()
            .get(&Key::from("$ldapUsersOnly"))
            .cloned()
            .is_none_or(|v| v == Value::Bool(false))
    );
}

#[test]
fn testCsrfTokenManagersAreRegisteredForTheirTokenId() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["default" => php_array!["id" => "foo"]],
    "firewalls" => php_array![
        "custom_manager" => php_array![
            "http_basic" => Value::Null,
            "logout" => php_array!["csrf_token_manager" => "app.csrf_token_manager"],
        ],
        "default_manager" => php_array![
            "http_basic" => Value::Null,
            "logout" => php_array!["enable_csrf" => true, "csrf_token_id" => "other_logout"],
        ],
        "no_csrf" => php_array!["http_basic" => Value::Null, "logout" => true],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        norm(
            &container
                .get_definition("security.csrf_token_manager_locator")
                .unwrap()
                .argument(0)
                .unwrap()
        ),
        norm(&Value::Array(php_array![
            "logout" => ServiceClosureArgument::new(Value::from(Reference::new("app.csrf_token_manager"))).to_value(),
        ]))
    );
}

#[test]
fn testTheDelegatingCsrfTokenManagerIsRemovedWhenNoFirewallNeedsIt() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["default" => php_array!["id" => "foo"]],
                "firewalls" => php_array![
                    "some_firewall" => php_array![
                        "http_basic" => Value::Null,
                        "logout" => php_array!["enable_csrf" => true],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert!(!container.has_definition("security.delegating_csrf_token_manager"));
    assert!(!container.has_definition("security.csrf_token_manager_locator"));
}

#[test]
fn testTwoFirewallsCannotMapTheSameTokenIdToDifferentCsrfTokenManagers() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["default" => php_array!["id" => "foo"]],
    "firewalls" => php_array![
        "first" => php_array![
            "http_basic" => Value::Null,
            "logout" => php_array!["csrf_token_manager" => "app.csrf_token_manager"],
        ],
        "second" => php_array![
            "http_basic" => Value::Null,
            "logout" => php_array!["csrf_token_manager" => "app.other_csrf_token_manager"],
        ],
    ],
])).unwrap();
    assert_throws(
        || {
            container.compile(false)?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The \"second\" firewall configures a \"csrf_token_manager\" for ",
            "the \"logout\" token id, but another firewall already ",
            "configured a different one. Give them distinct ",
            "\"csrf_token_id\" values."
        ),
    );
}

#[test]
fn testSwitchUserCsrfTokenManagersAreRegisteredForTheirTokenId() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["default" => php_array!["id" => "foo"]],
    "firewalls" => php_array![
        "custom_manager" => php_array![
            "http_basic" => Value::Null,
            "switch_user" => php_array!["csrf_token_manager" => "app.csrf_token_manager"],
        ],
        "default_manager" => php_array![
            "http_basic" => Value::Null,
            "switch_user" => php_array!["enable_csrf" => true, "csrf_token_id" => "other_switch_user"],
        ],
        "no_csrf" => php_array!["http_basic" => Value::Null, "switch_user" => true],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        norm(
            &container
                .get_definition("security.csrf_token_manager_locator")
                .unwrap()
                .argument(0)
                .unwrap()
        ),
        norm(&Value::Array(php_array![
            "switch_user" => ServiceClosureArgument::new(Value::from(Reference::new("app.csrf_token_manager"))).to_value(),
        ]))
    );
}

#[test]
fn testSwitchUserAndLogoutCannotMapTheSameTokenIdToDifferentCsrfTokenManagers() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["default" => php_array!["id" => "foo"]],
                "firewalls" => php_array![
                    "main" => php_array![
                        "http_basic" => Value::Null,
                        "logout" => php_array![
                            "csrf_token_id" => "shared",
                            "csrf_token_manager" => "app.csrf_token_manager",
                        ],
                        "switch_user" => php_array![
                            "csrf_token_id" => "shared",
                            "csrf_token_manager" => "app.other_csrf_token_manager",
                        ],
                    ],
                ],
            ]),
        )
        .unwrap();
    assert_throws(
        || {
            container.compile(false)?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The \"main\" firewall configures a \"csrf_token_manager\" for ",
            "the \"shared\" token id, but another firewall already ",
            "configured a different one. Give them distinct ",
            "\"csrf_token_id\" values."
        ),
    );
}

#[rstest]
#[case::alone(PhpArray::new(), "security.authenticator.access_token.main")]
#[case::next_to_http_basic(php_array!["http_basic" => true], "security.authenticator.http_basic.main")]
#[case::next_to_form_login(php_array!["form_login" => true], "security.authenticator.form_login.main")]
#[case::explicitly_configured(php_array!["http_basic" => true, "entry_point" => "access_token"], "security.authenticator.access_token.main")]
fn testAccessTokenIsAFallbackEntryPoint(
    #[case] firewall: PhpArray,
    #[case] expected_entry_point: &str,
) {
    let (mut container, _) = get_raw_container();
    container
        .register("token_handler", Some("stdClass"))
        .unwrap();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["default" => php_array!["id" => "foo"]],
    "firewalls" => php_array![
        "main" => union(firewall, &php_array!["access_token" => php_array!["token_handler" => "token_handler"]]),
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        container
            .get_definition("security.firewall.map.config.main")
            .unwrap()
            .argument(7)
            .unwrap(),
        Value::from(expected_entry_point)
    );
}

#[test]
fn testStatelessAccessTokenFirewallReadsTheUserOfTheTestClientInTestMode() {
    let (mut container, _) = get_raw_container();
    container.register("test.client", Some("stdClass")).unwrap();
    container
        .register("token_handler", Some("stdClass"))
        .unwrap();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["default" => php_array!["id" => "foo"]],
                "firewalls" => php_array![
                    "main" => php_array![
                        "stateless" => true,
                        "access_token" => php_array!["token_handler" => "token_handler"],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    let definition = container
        .get_definition("security.authenticator.access_token.test_browser.main")
        .unwrap();
    assert_eq!(
        definition.class().as_deref(),
        Some(TEST_BROWSER_ACCESS_TOKEN_AUTHENTICATOR)
    );
    let decorated = definition.decorated_service().unwrap();
    assert_eq!(
        (
            decorated.id.as_str(),
            decorated.renamed_id,
            decorated.priority,
            decorated.invalid_behavior
        ),
        ("security.authenticator.access_token.main", None, 0, None)
    );
    assert_eq!(
        norm(&Value::Array(definition.arguments())),
        norm(&Value::Array(php_array![
            Value::from(Reference::new(
                "security.authenticator.access_token.test_browser.main.inner"
            )),
            "main",
            Value::from(Reference::new("foo")),
        ]))
    );
}

#[rstest]
#[case::stateless_outside_test_mode(true, false)]
#[case::stateful_in_test_mode(false, true)]
fn testFirewallDoesNotReadTheUserOfTheTestClient(#[case] stateless: bool, #[case] test_mode: bool) {
    let (mut container, _) = get_raw_container();
    if test_mode {
        container.register("test.client", Some("stdClass")).unwrap();
    }
    container
        .register("token_handler", Some("stdClass"))
        .unwrap();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["default" => php_array!["id" => "foo"]],
                "firewalls" => php_array![
                    "main" => php_array![
                        "stateless" => stateless,
                        "access_token" => php_array!["token_handler" => "token_handler"],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert!(!container.has_definition("security.authenticator.access_token.test_browser.main"));
}

#[test]
fn testUserCheckerOnRefreshRegistersAListenerForTheUserCheckerOfTheFirewall() {
    let (mut container, _) = get_raw_container();
    container
        .register("app.user_checker", Some(IN_MEMORY_USER_CHECKER))
        .unwrap();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "firewalls" => php_array![
                    "main" => php_array![
                        "user_checker" => "app.user_checker",
                        "user_checker_on_refresh" => true,
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    let listener = container
        .get_definition("security.listener.user_checker_on_refresh.main")
        .unwrap();
    assert_eq!(
        id(&listener.argument(0).unwrap()),
        "security.user_checker.main"
    );
    assert_eq!(
        container
            .get_alias("security.user_checker.main")
            .unwrap()
            .id(),
        "app.user_checker"
    );
    assert_eq!(
        listener.tag("kernel.event_listener"),
        php_array![php_array![
            "dispatcher" => "security.event_dispatcher.main",
            "event" => CHECK_REFRESHED_USER_EVENT,
        ],]
    );
}

#[test]
fn testNoUserCheckerOnRefreshListenerByDefault() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "firewalls" => php_array!["main" => php_array!["http_basic" => true]],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert!(!container.has_definition("security.listener.user_checker_on_refresh.main"));
}

#[test]
fn testUserCheckerOnRefreshRequiresAStatefulFirewall() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "firewalls" => php_array![
                    "main" => php_array!["stateless" => true, "user_checker_on_refresh" => true],
                ],
            ]),
        )
        .unwrap();
    assert_throws(
        || {
            container.compile(false)?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The \"user_checker_on_refresh\" option of the \"main\" firewall ",
            "requires a stateful firewall"
        ),
    );
}

#[test]
fn testUserNotFoundPasswordCheckListenerIsRegisteredPerFirewall() {
    let (mut container, security) = get_raw_container();
    security.add_user_provider_factory(Arc::new(TestEntityProviderFactory));
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array![
        "admins" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
        "customers" => php_array!["entity" => php_array!["class" => "App\\Entity\\Customer"]],
    ],
    "firewalls" => php_array![
        "admin" => php_array![
            "pattern" => "^/admin",
            "provider" => "admins",
            "http_basic" => true,
        ],
        "main" => php_array!["provider" => "customers", "http_basic" => true],
    ],
])).unwrap();
    container.compile(false).unwrap();
    for (firewall_name, user_class) in
        [("admin", IN_MEMORY_USER), ("main", "App\\Entity\\Customer")]
    {
        let listener = container
            .get_definition(&format!(
                "security.listener.user_not_found_password_check.{firewall_name}"
            ))
            .unwrap();
        assert_eq!(
            listener.class().as_deref(),
            Some(
                "Symfony\\Component\\Security\\Http\\EventListener\\UserNotFoundPasswordCheckListener"
            )
        );
        assert_eq!(
            id(&listener.argument(0).unwrap()),
            "security.password_hasher_factory"
        );
        assert_eq!(listener.argument(1).unwrap(), Value::from(user_class));
        assert_eq!(
            listener.tag("kernel.event_subscriber"),
            php_array![
                php_array!["dispatcher" => format!("security.event_dispatcher.{firewall_name}")]
            ]
        );
    }
}

#[rstest]
#[case::memory(php_array![
    "default" => php_array![
        "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
    ],
], php_array!["http_basic" => true], IN_MEMORY_USER)]
#[case::entity(php_array![
    "default" => php_array!["entity" => php_array!["class" => "App\\Entity\\Customer"]],
], php_array!["http_basic" => true], "App\\Entity\\Customer")]
#[case::id(php_array!["default" => php_array!["id" => "app.user_provider"]], php_array!["http_basic" => true], PASSWORD_AUTHENTICATED_USER_INTERFACE)]
#[case::chain(php_array![
    "default" => php_array![
        "chain" => php_array!["providers" => php_array!["users", "customers"]],
    ],
    "users" => php_array![
        "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
    ],
    "customers" => php_array!["entity" => php_array!["class" => "App\\Entity\\Customer"]],
], php_array!["provider" => "default", "http_basic" => true], IN_MEMORY_USER)]
#[case::chain_starting_with_a_provider_of_unknown_class(php_array![
    "default" => php_array![
        "chain" => php_array!["providers" => php_array!["ids", "customers"]],
    ],
    "ids" => php_array!["id" => "app.user_provider"],
    "customers" => php_array!["entity" => php_array!["class" => "App\\Entity\\Customer"]],
], php_array!["provider" => "default", "http_basic" => true], "App\\Entity\\Customer")]
#[case::chain_of_providers_of_unknown_class(php_array![
    "default" => php_array!["chain" => php_array!["providers" => php_array!["ids"]]],
    "ids" => php_array!["id" => "app.user_provider"],
], php_array!["provider" => "default", "http_basic" => true], PASSWORD_AUTHENTICATED_USER_INTERFACE)]
#[case::no_default_provider(php_array![
    "users" => php_array![
        "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
    ],
    "customers" => php_array!["entity" => php_array!["class" => "App\\Entity\\Customer"]],
], php_array!["http_basic" => php_array!["provider" => "users"]], PASSWORD_AUTHENTICATED_USER_INTERFACE)]
fn testUserNotFoundPasswordCheckListenerUsesTheUserClassOfTheDefaultProvider(
    #[case] providers: PhpArray,
    #[case] firewall: PhpArray,
    #[case] expected_user_class: &str,
) {
    let (mut container, security) = get_raw_container();
    security.add_user_provider_factory(Arc::new(TestEntityProviderFactory));
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => providers,
                "firewalls" => php_array!["main" => firewall],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        container
            .get_definition("security.listener.user_not_found_password_check.main")
            .unwrap()
            .argument(1)
            .unwrap(),
        Value::from(expected_user_class)
    );
}

#[rstest]
#[case::case_1("none", true)]
#[case::case_2("account_status", true)]
#[case::case_3("all", false)]
fn testUserNotFoundPasswordCheckListenerIsRegisteredUnlessAllSecurityErrorsAreExposed(
    #[case] expose_security_errors: &str,
    #[case] registered: bool,
) {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "expose_security_errors" => expose_security_errors,
    "providers" => php_array![
        "default" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
    ],
    "firewalls" => php_array!["main" => php_array!["http_basic" => true]],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        container.has_definition("security.listener.user_not_found_password_check.main"),
        registered
    );
}

#[rstest]
#[case::case_1(true)]
#[case::case_2(false)]
fn testLdapUsersOnlyHashesThePasswordOfLdapLogins(#[case] ldap_users_only: bool) {
    let (mut container, _) = get_raw_container();
    container
        .register("Symfony\\Component\\Ldap\\Ldap", Some(LDAP))
        .unwrap()
        .add_tag("ldap", PhpArray::new());
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array![
        "directory" => php_array![
            "ldap" => php_array![
                "service" => "Symfony\\Component\\Ldap\\Ldap",
                "base_dn" => "dc=example,dc=com",
            ],
        ],
        "local" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
        "chain" => php_array![
            "chain" => php_array!["providers" => php_array!["directory", "local"]],
        ],
    ],
    "firewalls" => php_array![
        "main" => php_array![
            "provider" => "chain",
            "form_login_ldap" => php_array![
                "service" => "Symfony\\Component\\Ldap\\Ldap",
                "ldap_users_only" => ldap_users_only,
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    let user_not_found_listener = container
        .get_definition("security.listener.user_not_found_password_check.main")
        .unwrap();
    assert_eq!(
        user_not_found_listener.argument(1).unwrap(),
        Value::from(IN_MEMORY_USER)
    );
    assert_eq!(
        user_not_found_listener.argument(2).unwrap(),
        Value::from(ldap_users_only)
    );
    assert_eq!(
        container
            .get_definition("security.listener.user_checker.main")
            .unwrap()
            .argument(2)
            .unwrap(),
        Value::from(ldap_users_only)
    );
    let ldap_listener = container
        .get_definition("security.listener.form_login_ldap.main")
        .unwrap();
    let expected = if ldap_users_only {
        php_array![
            Value::from(Reference::new("security.ldap_locator")),
            Value::from(Reference::new("security.password_hasher_factory")),
            IN_MEMORY_USER
        ]
    } else {
        php_array![Value::from(Reference::new("security.ldap_locator"))]
    };
    assert_eq!(
        norm(&Value::Array(ldap_listener.arguments())),
        norm(&Value::Array(expected))
    );
}

#[test]
fn testLdapUsersOnlyHashesThePasswordInEveryLdapListenerOfTheFirewall() {
    let (mut container, _) = get_raw_container();
    container
        .register("Symfony\\Component\\Ldap\\Ldap", Some(LDAP))
        .unwrap()
        .add_tag("ldap", PhpArray::new());
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array![
        "directory" => php_array![
            "ldap" => php_array![
                "service" => "Symfony\\Component\\Ldap\\Ldap",
                "base_dn" => "dc=example,dc=com",
            ],
        ],
        "local" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
        "chain" => php_array![
            "chain" => php_array!["providers" => php_array!["directory", "local"]],
        ],
    ],
    "firewalls" => php_array![
        "main" => php_array![
            "provider" => "chain",
            "entry_point" => "http_basic_ldap",
            "form_login_ldap" => php_array![
                "service" => "Symfony\\Component\\Ldap\\Ldap",
                "ldap_users_only" => true,
            ],
            "http_basic_ldap" => php_array!["service" => "Symfony\\Component\\Ldap\\Ldap"],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    // the first LDAP listener of the firewall checks the passports of all its LDAP authenticators
    let arguments = norm(&Value::Array(php_array![
        Value::from(Reference::new("security.ldap_locator")),
        Value::from(Reference::new("security.password_hasher_factory")),
        IN_MEMORY_USER,
    ]));
    for listener in [
        "security.listener.form_login_ldap.main",
        "security.listener.http_basic_ldap.main",
    ] {
        let listener = container.get_definition(listener).unwrap();
        assert_eq!(norm(&Value::Array(listener.arguments())), arguments);
    }
}

#[rstest]
#[case::case_1("none", true)]
#[case::case_2("account_status", false)]
#[case::case_3("all", false)]
fn testUserCheckerListenerHashesPasswordsUnlessAccountStatusErrorsAreExposed(
    #[case] expose_security_errors: &str,
    #[case] hashes: bool,
) {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "expose_security_errors" => expose_security_errors,
    "providers" => php_array![
        "default" => php_array![
            "memory" => php_array!["users" => php_array!["bob" => php_array!["password" => "x"]]],
        ],
    ],
    "firewalls" => php_array!["main" => php_array!["http_basic" => true]],
])).unwrap();
    container.compile(false).unwrap();
    let hasher_factory = container
        .get_definition("security.listener.user_checker.main")
        .unwrap()
        .argument(1)
        .unwrap();
    if hashes {
        assert_eq!(id(&hasher_factory), "security.password_hasher_factory");
    } else {
        assert!(hasher_factory.is_null());
    }
}

/// A stateful firewall stores the token in the session, so the cookie alone would stand for an
/// access token nobody has to sign for any more.
#[test]
fn testDpopRequiresAStatelessFirewall() {
    let (mut container, _) = get_raw_container();
    container
        .register("token_handler", Some("stdClass"))
        .unwrap();
    container.load_from_extension("security", Some(php_array![
    "firewalls" => php_array![
        "main" => php_array![
            "access_token" => php_array!["token_handler" => "token_handler", "dpop" => true],
        ],
    ],
])).unwrap();
    assert_throws(
        || {
            container.compile(false)?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The \"dpop\" option of the \"access_token\" authenticator ",
            "requires the \"main\" firewall to be stateless"
        ),
    );
}

#[test]
fn testDpopOnAStatelessFirewallIsAccepted() {
    let (mut container, _) = get_raw_container();
    container
        .register("token_handler", Some("stdClass"))
        .unwrap();
    container.load_from_extension("security", Some(php_array![
    "firewalls" => php_array![
        "main" => php_array![
            "stateless" => true,
            "access_token" => php_array!["token_handler" => "token_handler", "dpop" => true],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert!(
        container.has_definition("security.authenticator.access_token.sender_constraint.dpop.main")
    );
}

#[test]
fn testOidcLoginRegistersTheTokenRefreshListenerAfterTheContextListener() {
    // the listener renews the tokens the context listener just restored from the
    // session, so it is worthless anywhere before it
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "firewalls" => php_array![
                    "main" => php_array![
                        "oidc_login" => php_array![
                            "provider_uri" => "https://provider.example.com",
                            "client_id" => "my-client-id",
                            "client_authentication" => "app.client_authentication",
                            "refresh_access_token" => true,
                        ],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    let listeners_iterator_argument = container
        .get_definition("security.firewall.map.context.main")
        .unwrap()
        .argument(0)
        .unwrap();
    let firewall_listeners: Vec<String> = values(&listeners_iterator_argument)
        .values()
        .map(id)
        .collect();
    let position = |id: &str| {
        firewall_listeners
            .iter()
            .position(|listener| listener == id)
    };
    assert!(
        position("security.authenticator.oidc_login.token_refresh_listener.main").unwrap()
            > position("security.context_listener.0").unwrap()
    );
}

#[test]
fn testOidcLoginRegistersNoTokenRefreshListenerByDefault() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "firewalls" => php_array![
                    "main" => php_array![
                        "oidc_login" => php_array![
                            "provider_uri" => "https://provider.example.com",
                            "client_id" => "my-client-id",
                            "client_authentication" => "app.client_authentication",
                        ],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    let listeners_iterator_argument = container
        .get_definition("security.firewall.map.context.main")
        .unwrap()
        .argument(0)
        .unwrap();
    let firewall_listeners: Vec<String> = values(&listeners_iterator_argument)
        .values()
        .map(id)
        .collect();
    assert!(
        !firewall_listeners
            .iter()
            .any(|id| id == "security.authenticator.oidc_login.token_refresh_listener.main")
    );
}

#[test]
fn testDisableLogoutTarget() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "firewalls" => php_array![
                    "main" => php_array!["logout" => php_array!["target" => Value::Null]],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert!(!container.has_definition("security.logout.listener.default.main"));
}

#[rstest]
#[case::enabled(php_array![php_array!["test" => true]])]
#[case::is_null(php_array![php_array!["test" => Value::Null]])]
#[case::parameter(php_array![php_array!["test" => "%app.test%"]])]
#[case::last_one_wins(php_array![
    php_array!["test" => false],
    php_array!["test" => true],
    php_array!["secret" => "s3cr3t"],
])]
fn testHashersUseTheLowestCostsWhenFrameworkTestIsEnabled(#[case] framework_configs: PhpArray) {
    let hashers = get_password_hashers_map(
        &framework_configs,
        php_array![
            "App\\User" => "auto",
            "App\\Admin" => "bcrypt",
            "App\\Legacy" => php_array!["algorithm" => "bcrypt", "cost" => 12],
        ],
        "",
    );
    let user = at(&hashers, "App\\User");
    assert_eq!(
        ["algorithm", "cost", "memory_cost", "time_cost"].map(|key| at(&user, key)),
        [
            Value::from("auto"),
            Value::from(4),
            Value::from(10),
            Value::from(3)
        ]
    );
    assert_eq!(
        at(&at(&hashers, "App\\Admin"), "arguments"),
        Value::Array(php_array![3, 10 << 10, 4, "2y"])
    );
    assert_eq!(
        at(&at(&hashers, "App\\Legacy"), "arguments"),
        Value::Array(php_array![3, 10 << 10, 12, "2y"])
    );
}

#[rstest]
#[case::unset(php_array![php_array!["secret" => "s3cr3t"]])]
#[case::disabled(php_array![php_array!["test" => false]])]
#[case::last_one_wins(php_array![php_array!["test" => true], php_array!["test" => false]])]
#[case::undefined_env_var(php_array![php_array!["test" => "%env(bool:UNDEFINED_FRAMEWORK_TEST)%"]])]
fn testHashersKeepTheirDefaultCostsWhenFrameworkTestIsNotEnabled(
    #[case] framework_configs: PhpArray,
) {
    let hashers = get_password_hashers_map(
        &framework_configs,
        php_array![
            "App\\User" => "auto",
            "App\\Admin" => "bcrypt",
        ],
        "",
    );
    let user = at(&hashers, "App\\User");
    assert_eq!(
        ["algorithm", "cost", "memory_cost", "time_cost"].map(|key| at(&user, key)),
        [Value::from("auto"), Value::Null, Value::Null, Value::Null]
    );
    assert_eq!(
        at(&at(&hashers, "App\\Admin"), "arguments"),
        Value::Array(php_array![Value::Null, Value::Null, Value::Null, "2y"])
    );
}

#[rstest]
#[case::case_1("true", Value::from(4))]
#[case::case_2("false", Value::Null)]
fn testFrameworkTestSetByAnEnvVarDrivesTheHasherCosts(#[case] env: &str, #[case] cost: Value) {
    let hashers = get_password_hashers_map(
        &php_array![php_array!["test" => "%env(bool:FRAMEWORK_TEST)%"]],
        php_array!["App\\User" => "bcrypt"],
        env,
    );
    assert_eq!(at(&at(&at(&hashers, "App\\User"), "arguments"), 2), cost);
}

#[rstest]
#[case::remember_me_handler(php_array!["remember_me" => php_array!["secret" => "key"]], "security.authenticator.remember_me_handler.main")]
#[case::persistent_remember_me_handler(php_array![
    "remember_me" => php_array!["secret" => "key", "token_provider" => "app.token_provider"],
], "security.authenticator.remember_me_handler.main")]
#[case::login_link_handler(php_array![
    "login_link" => php_array![
        "check_route" => "login_check",
        "signature_properties" => php_array!["id"],
    ],
], "security.authenticator.login_link_handler.main")]
#[case::custom_success_handler(php_array![
    "form_login" => php_array!["success_handler" => "app.success_handler"],
], "security.authentication.success_handler.main.form_login")]
#[case::custom_failure_handler(php_array![
    "form_login" => php_array!["failure_handler" => "app.failure_handler"],
], "security.authentication.failure_handler.main.form_login")]
fn testServicesOnlyNeededToAuthenticateAreLazy(
    #[case] authenticator: PhpArray,
    #[case] service_id: &str,
) {
    let (mut container, _) = get_raw_container();
    container.register("cache.app", Some("stdClass")).unwrap();
    container
        .register("app.token_provider", Some("stdClass"))
        .unwrap();
    container
        .register("app.success_handler", Some("stdClass"))
        .unwrap();
    container
        .register("app.failure_handler", Some("stdClass"))
        .unwrap();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["default" => php_array!["memory" => Value::Null]],
                "firewalls" => php_array!["main" => authenticator],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert!(container.get_definition(service_id).unwrap().is_lazy());
}

#[test]
fn testOidcLoginAcceptsEnvironmentVariables() {
    // "provider_uri" carries a validator, so declaring it ->cannotBeEmpty() would make
    // the Config component reject environment variables on it altogether. The scheme of
    // the resolved value is checked at runtime by OidcDiscovery instead.
    let (mut container, _) = get_raw_container();
    // the pass that validates configuration against env placeholders is an
    // optimization pass, which getRawContainer() replaces: put it back, otherwise
    // the env vars are simply skipped and this test guards nothing
    container
        .get_compiler_pass_config()
        .set_optimization_passes(vec![
            Pass::new(ValidateEnvPlaceholdersPass::new()),
            Pass::new(ResolveChildDefinitionsPass::new()),
        ]);
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
                "firewalls" => php_array![
                    "main" => php_array![
                        "oidc_login" => php_array![
                            "provider_uri" => "%env(OIDC_PROVIDER_URI)%",
                            "client_id" => "%env(OIDC_CLIENT_ID)%",
                            "client_authentication" => "app.client_authentication",
                        ],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert!(container.has_definition("security.authenticator.oidc_login.main"));
}

#[test]
fn testFirewallOptionsResolveEnvVars() {
    let (mut container, _) = get_raw_container();
    container.set_parameter("env(SECURITY_FLAG)", "0").unwrap();
    container
        .set_parameter("env(SECURITY_USER_CHECKER)", "security.user_checker")
        .unwrap();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "firewalls" => php_array![
                    "disabled" => php_array!["security" => "%env(bool:SECURITY_FLAG)%"],
                    "main" => php_array![
                        "stateless" => "%env(bool:SECURITY_FLAG)%",
                        "lazy" => "%env(bool:SECURITY_FLAG)%",
                        "user_checker" => "%env(SECURITY_USER_CHECKER)%",
                        "user_checker_on_refresh" => "%env(bool:SECURITY_FLAG)%",
                        "http_basic" => true,
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert!(!container.has_definition("security.authenticator.manager.disabled"));
    assert!(container.has_definition("security.listener.session.main"));
    assert!(!container.has_definition("security.listener.user_checker_on_refresh.main"));
    assert_eq!(
        container
            .get_alias("security.user_checker.main")
            .unwrap()
            .id(),
        "security.user_checker"
    );
    assert_eq!(
        container
            .get_definition("security.firewall.map.context.main")
            .unwrap()
            .class()
            .as_deref(),
        Some(FIREWALL_CONTEXT)
    );
}

#[test]
fn testSecurityErrorLevelResolvesEnvVars() {
    let (mut container, _) = get_raw_container();
    container
        .set_parameter("env(SECURITY_ERROR_LEVEL)", "all")
        .unwrap();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "expose_security_errors" => "%env(SECURITY_ERROR_LEVEL)%",
                "firewalls" => php_array!["main" => php_array!["http_basic" => true]],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert!(!container.has_definition("security.listener.user_not_found_password_check.main"));
}

#[rstest]
#[case::https(
    "https://metadata.example.com/config",
    Value::from("https://metadata.example.com/config")
)]
#[case::loopback_http("http://[::1]:8080/config", Value::from("http://[::1]:8080/config"))]
#[case::empty(
    "",
    Value::from("https://provider.example.com/tenant/.well-known/openid-configuration")
)]
#[case::remote_http("http://provider.internal/config", Value::Null)]
fn testOidcLoginResolvesDiscoveryEnvironmentVariables(
    #[case] uri: &str,
    #[case] expected_url: Value,
) {
    let (mut container, _) = get_raw_container();
    container
        .get_compiler_pass_config()
        .set_optimization_passes(vec![
            Pass::new(ValidateEnvPlaceholdersPass::new()),
            Pass::new(ResolveChildDefinitionsPass::new()),
        ]);
    container
        .register("app.oidc_client", Some(MOCK_HTTP_CLIENT))
        .unwrap();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
                "firewalls" => php_array![
                    "main" => php_array![
                        "oidc_login" => php_array![
                            "provider_uri" => "https://provider.example.com/tenant",
                            "discovery_uri" => "%env(SYMFONY_TEST_OIDC_DISCOVERY_URI)%",
                            "client_id" => "app",
                            "client_authentication" => "none",
                            "http_client" => "app.oidc_client",
                        ],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    let definition = container
        .get_definition("security.authenticator.oidc_login.discovery.main")
        .unwrap();
    assert_eq!(id(&definition.argument(0).unwrap()), "app.oidc_client");
    assert_eq!(
        definition.argument(3).unwrap(),
        Value::from("https://provider.example.com/tenant")
    );
    let requested = Arc::new(Mutex::new(None));
    let http_client = Arc::new(MockHttpClient::with_factory(ResponseFactory::callback({
        let requested = Arc::clone(&requested);
        move |_: &str, url: &[u8], _: &PhpArray| {
            *requested.lock().unwrap() = Some(String::from_utf8_lossy(url).into_owned());
            Ok(JsonMockResponse::new(
                &Value::Array(php_array![
                    "issuer" => "https://provider.example.com/tenant",
                    "authorization_endpoint" => "https://provider.example.com/authorize",
                    "token_endpoint" => "https://provider.example.com/token",
                    "userinfo_endpoint" => "https://provider.example.com/userinfo",
                ]),
                PhpArray::new(),
            )
            .unwrap()
            .into())
        }
    })));
    set_env(&mut container, "SYMFONY_TEST_OIDC_DISCOVERY_URI", uri);
    let resolved_uri = container
        .resolve_env_placeholders(definition.argument(2).unwrap(), &EnvFormat::Resolve, None)
        .unwrap();
    let names = |index: i64| {
        definition
            .argument(index)
            .unwrap()
            .as_array()
            .unwrap()
            .values()
            .map(text)
            .collect()
    };
    let discovery = OidcDiscovery::new(
        Arc::clone(&http_client) as Arc<dyn HttpClientInterface>,
        Arc::new(ArrayAdapter::default()),
        OidcDiscoveryOptions {
            open_id_configuration_url: text(&resolved_uri),
            issuer: Some(text(&definition.argument(3).unwrap())),
            cache_ttl: Some(3600),
            cache_key: None,
            checked_endpoints: names(6),
            checked_mtls_aliases: names(7),
        },
    );
    if expected_url.is_null() {
        let error = discovery.get_issuer().unwrap_err();
        assert!(
            error.is_a("Symfony\\Component\\Security\\Core\\Exception\\AuthenticationException")
        );
        assert!(
            error.message.contains("must use HTTPS"),
            "{}",
            error.message
        );
        assert_eq!(http_client.get_requests_count(), 0);
    } else {
        assert_eq!(
            discovery.get_issuer().unwrap(),
            "https://provider.example.com/tenant"
        );
        assert_eq!(requested.lock().unwrap().clone(), Some(text(&expected_url)));
    }
}

#[test]
fn testOidcLoginUsesTheFirewallUserProvider() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array![
                    "oidc" => php_array!["oidc" => Value::Null],
                    "in_memory" => php_array!["memory" => Value::Null],
                ],
                "firewalls" => php_array![
                    "main" => php_array![
                        "provider" => "oidc",
                        "oidc_login" => php_array![
                            "provider_uri" => "https://provider.example.com",
                            "client_id" => "my-client-id",
                            "client_authentication" => "app.client_authentication",
                        ],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    let authenticator = container
        .get_definition("security.authenticator.oidc_login.main")
        .unwrap();
    assert_eq!(
        id(&authenticator.argument(1).unwrap()),
        "security.user.provider.concrete.oidc"
    );
}

#[test]
fn testOidcLoginVerifiesTheIdTokenSignature() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
                "firewalls" => php_array![
                    "main" => php_array![
                        "oidc_login" => php_array![
                            "provider_uri" => "https://provider.example.com",
                            "client_id" => "my-client-id",
                            "client_authentication" => "app.client_authentication",
                        ],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    let verifier = container
        .get_definition("security.authenticator.oidc_login.signature_verifier.main")
        .unwrap();
    assert_eq!(verifier.class().as_deref(), Some(OIDC_SIGNATURE_VERIFIER));
    assert_eq!(
        verifier.argument(3).unwrap(),
        Value::Array(php_array!["RS256"])
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.main")
            .unwrap()
            .argument(10)
            .unwrap()),
        "security.authenticator.oidc_login.signature_verifier.main"
    );
}

#[test]
fn testOidcLoginCanSkipTheIdTokenSignatureVerification() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
                "firewalls" => php_array![
                    "main" => php_array![
                        "oidc_login" => php_array![
                            "provider_uri" => "https://provider.example.com",
                            "client_id" => "my-client-id",
                            "client_authentication" => "app.client_authentication",
                            "id_token_signature" => php_array!["required" => false],
                        ],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    assert!(!container.has_definition("security.authenticator.oidc_login.signature_verifier.main"));
    assert!(
        container
            .get_definition("security.authenticator.oidc_login.main")
            .unwrap()
            .argument(10)
            .unwrap()
            .is_null()
    );
}

#[test]
fn testOidcLoginSupportsAPublicClient() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
                "firewalls" => php_array![
                    "main" => php_array![
                        "oidc_login" => php_array![
                            "provider_uri" => "https://provider.example.com",
                            "client_id" => "my-client-id",
                            "client_authentication" => "security.oauth2.client_authentication.none",
                        ],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    let client = container
        .get_definition("security.authenticator.oidc_login.client.main")
        .unwrap();
    assert_eq!(client.class().as_deref(), Some(OIDC_CLIENT));
    assert_eq!(
        container
            .get_definition("security.oauth2.client_authentication.none")
            .unwrap()
            .class()
            .as_deref(),
        Some(NO_CLIENT_AUTHENTICATION)
    );
}

/// The assertion methods are wired end to end: the JSON-encoded key becomes a JWK built by
/// a definition of its own, which the client authentication takes as its first argument.
#[test]
fn testOidcLoginBuildsThePrivateKeyJwtClientAuthentication() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array![
                    "private_key_jwt" => php_array!["key" => OIDC_SIGNING_KEY, "algorithm" => "ES256"],
                ],
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    let client_authentication = container
        .get_definition("security.authenticator.oidc_login.client_authentication.main")
        .unwrap();
    assert_eq!(
        client_authentication.class().as_deref(),
        Some(PRIVATE_KEY_JWT)
    );
    assert_eq!(
        client_authentication.argument(1).unwrap(),
        Value::from("ES256")
    );
    assert_eq!(client_authentication.argument(2).unwrap(), Value::from(60));
    assert_eq!(id(&client_authentication.argument(3).unwrap()), "clock");
    let signing_key = client_authentication.argument(0).unwrap();
    assert_eq!(
        definition(&signing_key).factory(),
        Value::Array(php_array![JWK, "createFromJson"])
    );
    assert_eq!(
        definition(&signing_key).argument(0).unwrap(),
        Value::from(OIDC_SIGNING_KEY)
    );
}

#[test]
fn testOidcLoginBuildsTheClientSecretJwtClientAuthentication() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_jwt" => "a-client-secret-of-thirty-two-by"],
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    let client_authentication = container
        .get_definition("security.authenticator.oidc_login.client_authentication.main")
        .unwrap();
    assert_eq!(
        client_authentication.class().as_deref(),
        Some(CLIENT_SECRET_JWT)
    );
    assert_eq!(
        client_authentication.argument(0).unwrap(),
        Value::from("a-client-secret-of-thirty-two-by")
    );
    assert_eq!(
        client_authentication.argument(1).unwrap(),
        Value::from("HS256")
    );
    assert_eq!(client_authentication.argument(2).unwrap(), Value::from(60));
}

#[test]
fn testOidcLoginBuildsTheTlsClientAuthClientAuthentication() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_certificate" => php_array!["certificate" => "/certs/client.pem", "key" => "/certs/client.key"],
                "client_authentication" => php_array!["tls_client_auth" => true],
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    let client = container
        .get_definition("security.authenticator.oidc_login.client.main")
        .unwrap();
    assert_eq!(
        container
            .find_definition(&id(&client.argument(3).unwrap()))
            .unwrap()
            .class()
            .as_deref(),
        Some(TLS_CLIENT_AUTH)
    );
    assert_eq!(
        client.argument(4).unwrap(),
        Value::Array(php_array![
            "local_cert" => "/certs/client.pem",
            "local_pk" => "/certs/client.key",
            "passphrase" => Value::Null,
        ])
    );
}

#[test]
fn testOidcLoginBuildsTheSelfSignedTlsClientAuthClientAuthentication() {
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
                "firewalls" => php_array![
                    "main" => php_array![
                        "oidc_login" => php_array![
                            "provider_uri" => "https://provider.example.com",
                            "client_id" => "my-client-id",
                            "client_certificate" => "/certs/self-signed.pem",
                            "client_authentication" => "self_signed_tls_client_auth",
                        ],
                    ],
                ],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    let client = container
        .get_definition("security.authenticator.oidc_login.client.main")
        .unwrap();
    assert_eq!(
        container
            .find_definition(&id(&client.argument(3).unwrap()))
            .unwrap()
            .class()
            .as_deref(),
        Some(SELF_SIGNED_TLS_CLIENT_AUTH)
    );
    assert_eq!(
        client.argument(4).unwrap(),
        Value::Array(php_array![
            "local_cert" => "/certs/self-signed.pem",
            "local_pk" => Value::Null,
            "passphrase" => Value::Null,
        ])
    );
}

#[test]
fn testOidcLoginCarriesAClientCertificateBesideAnotherAuthenticationMethod() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_certificate" => "/certs/client.pem",
                "client_authentication" => php_array!["client_secret_basic" => "my-client-secret"],
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    let client = container
        .get_definition("security.authenticator.oidc_login.client.main")
        .unwrap();
    assert_eq!(
        container
            .find_definition(&id(&client.argument(3).unwrap()))
            .unwrap()
            .class()
            .as_deref(),
        Some(CLIENT_SECRET_BASIC)
    );
    assert_eq!(
        client.argument(4).unwrap(),
        Value::Array(php_array![
            "local_cert" => "/certs/client.pem",
            "local_pk" => Value::Null,
            "passphrase" => Value::Null,
        ])
    );
}

#[test]
fn testRouteLoaderIsAlwaysRegistered() {
    // the "security.yaml" routing recipe imports this loader unconditionally, so it
    // must exist even when no firewall declares a route
    let (mut container, _) = get_raw_container();
    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array!["default" => php_array!["memory" => Value::Null]],
                "firewalls" => php_array!["main" => php_array!["form_login" => Value::Null]],
            ]),
        )
        .unwrap();
    container.compile(false).unwrap();
    let loader = container.get_definition("security.route_loader").unwrap();
    assert_eq!(loader.class().as_deref(), Some(SECURITY_ROUTE_LOADER));
    assert!(
        loader
            .tags()
            .contains_key(&Key::from("routing.route_loader"))
    );
}

#[test]
fn testOidcLoginCallsTheProviderWithTheDefaultHttpClient() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.discovery.main")
            .unwrap()
            .argument(0)
            .unwrap()),
        "http_client"
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(0)
            .unwrap()),
        "http_client"
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.signature_verifier.main")
            .unwrap()
            .argument(2)
            .unwrap()),
        "http_client"
    );
}

#[test]
fn testOidcLoginCachesTheDocumentsOfTheProviderInTheDiscoveryPool() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.discovery.main")
            .unwrap()
            .argument(1)
            .unwrap()),
        "cache.security.discovery"
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.signature_verifier.main")
            .unwrap()
            .argument(1)
            .unwrap()),
        "cache.security.discovery"
    );
}

#[test]
fn testTheCachePoolsDeriveFromTheAppPoolAndAreClearedBetweenTests() {
    let (mut container, security) = get_raw_container();
    security.load(&[Value::Array(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array!["main" => php_array!["oidc_login" => php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
    ]]],
])], &mut container).unwrap();
    for id in ["cache.security.discovery", "cache.security"] {
        let pool = container.get_definition(id).unwrap();
        assert_eq!(pool.parent().as_deref(), Some("cache.app"), "{id}");
        assert_eq!(
            pool.tags(),
            php_array![
                "cache.pool" => php_array![PhpArray::new()],
                "kernel.test_state" => php_array![php_array!["method" => "clear"]],
                "container.remove_if_missing" => php_array![php_array!["service" => "cache.app"]],
            ],
            "{id}"
        );
    }
}

#[test]
fn testOidcLoginCallsTheProviderWithTheConfiguredHttpClient() {
    let (mut container, _) = get_raw_container();
    container
        .register("oidc.http_client", Some(MOCK_HTTP_CLIENT))
        .unwrap();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
                "http_client" => "oidc.http_client",
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.discovery.main")
            .unwrap()
            .argument(0)
            .unwrap()),
        "oidc.http_client"
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(0)
            .unwrap()),
        "oidc.http_client"
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.signature_verifier.main")
            .unwrap()
            .argument(2)
            .unwrap()),
        "oidc.http_client"
    );
}

#[test]
fn testOidcLoginBackChannelLogoutIsNotWiredUnlessItIsEnabled() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert!(!container.has_definition("security.authenticator.oidc_login.backchannel_logout.main"));
    assert!(
        !container
            .has_definition("security.authenticator.oidc_login.backchannel_logout_listener.main")
    );
    assert_eq!(
        container
            .get_parameter("security.oidc_login.backchannel_logout_paths")
            .unwrap(),
        Value::Array(PhpArray::new())
    );
}

#[test]
fn testOidcLoginBackChannelLogoutDeclaresItsEndpointAndRefusesTheSessionsThatEnded() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
                "backchannel_logout" => php_array!["enabled" => true, "path" => "/oidc/logout-token"],
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        container
            .get_parameter("security.oidc_login.backchannel_logout_paths")
            .unwrap(),
        Value::Array(php_array!["main" => "/oidc/logout-token"])
    );
    let back_channel_logout = container
        .get_definition("security.authenticator.oidc_login.backchannel_logout.main")
        .unwrap();
    assert_eq!(
        id(&back_channel_logout.argument(0).unwrap()),
        "security.authenticator.oidc_login.signature_verifier.main"
    );
    assert_eq!(
        back_channel_logout.argument(3).unwrap(),
        Value::from("my-client-id")
    );
    assert_eq!(
        id(&back_channel_logout.argument(4).unwrap()),
        "security.authenticator.oidc_login.ended_sessions.main"
    );
    let ended_sessions = container
        .get_definition("security.authenticator.oidc_login.ended_sessions.main")
        .unwrap();
    assert_eq!(id(&ended_sessions.argument(0).unwrap()), "cache.security");
    assert_eq!(ended_sessions.argument(1).unwrap(), Value::from("main"));
    assert_eq!(ended_sessions.argument(2).unwrap(), Value::from(86400));
    let listener = container
        .get_definition("security.authenticator.oidc_login.backchannel_logout_listener.main")
        .unwrap();
    assert_eq!(
        id(&listener.argument(0).unwrap()),
        "security.authenticator.oidc_login.ended_sessions.main"
    );
    assert_eq!(
        listener.tag("kernel.event_listener"),
        php_array![php_array!["event" => CHECK_REFRESHED_USER_EVENT]]
    );
}

#[test]
fn testOidcLoginBackChannelLogoutTakesTheCachePoolOfTheApplication() {
    let (mut container, _) = get_raw_container();
    container
        .register("app.shared_cache", Some("stdClass"))
        .unwrap();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
                "backchannel_logout" => php_array!["enabled" => true, "cache" => "app.shared_cache"],
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.ended_sessions.main")
            .unwrap()
            .argument(0)
            .unwrap()),
        "app.shared_cache"
    );
}

#[test]
fn testOidcLoginBackChannelLogoutRemembersAnEndedSessionForTheConfiguredLifetime() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
                "backchannel_logout" => php_array!["enabled" => true, "lifetime" => 604_800],
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.ended_sessions.main")
            .unwrap()
            .argument(2)
            .unwrap(),
        Value::from(604_800)
    );
}

#[test]
fn testOidcLoginBackChannelLogoutNeedsTheSignatureOfTheProvider() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
                "id_token_signature" => php_array!["required" => false],
                "backchannel_logout" => php_array!["enabled" => true],
            ],
        ],
    ],
])).unwrap();
    assert_throws(
        || {
            container.compile(false)?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The OIDC \"backchannel_logout\" option cannot be enabled while ",
            "\"id_token_signature.required\" is false"
        ),
    );
}

/// A stateless firewall restores no token, so the listener acting on a recorded end never runs.
#[test]
fn testOidcLoginBackChannelLogoutRequiresAStatefulFirewall() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "stateless" => true,
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
                "backchannel_logout" => true,
            ],
        ],
    ],
])).unwrap();
    assert_throws(
        || {
            container.compile(false)?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The OIDC \"backchannel_logout\" option of the \"main\" firewall ",
            "requires a stateful firewall"
        ),
    );
}

#[test]
fn testOidcLoginOnAStatelessFirewallWithoutBackChannelLogoutIsAllowed() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "stateless" => true,
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
            ],
        ],
    ],
])).unwrap();
    container.compile(false).unwrap();
    assert!(
        !container
            .has_definition("security.authenticator.oidc_login.backchannel_logout_listener.main")
    );
}

#[test]
fn testOidcLoginBackChannelLogoutPathMustBeAPath() {
    let (mut container, _) = get_raw_container();
    container.load_from_extension("security", Some(php_array![
    "providers" => php_array!["oidc" => php_array!["oidc" => Value::Null]],
    "firewalls" => php_array![
        "main" => php_array![
            "oidc_login" => php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
                "backchannel_logout" => php_array!["enabled" => true, "path" => "oidc/logout-token"],
            ],
        ],
    ],
])).unwrap();
    assert_throws(
        || {
            container.compile(false)?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The OIDC \"backchannel_logout.path\" option must be a path ",
            "starting with \"/\"."
        ),
    );
}
