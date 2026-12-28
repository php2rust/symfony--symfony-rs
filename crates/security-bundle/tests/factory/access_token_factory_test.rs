//! Port of `Tests/DependencyInjection/Security/Factory/AccessTokenFactoryTest.php`.
//!
//! PHP's `class_exists()` sees the packages installed with the bundle's
//! tests (web-token/jwt-library, symfony/http-client, symfony/cache,
//! symfony/console): the containers here have those classes in their
//! class registry, where the factories look them up.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Security/Factory/AccessTokenFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{ClassMetadata, ClassRegistry, ContainerBuilder, Definition};
use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory};
use php2rs_rustfony_security_bundle::dependency_injection::security::access_token::oidc_token_handler_factory::{
    HTTP_CLIENT_INTERFACE, JOSE_ALGORITHM, OIDC_TOKEN_GENERATE_COMMAND,
};
use php2rs_rustfony_security_bundle::dependency_injection::security::access_token::oidc_user_info_token_handler_factory::CACHE_INTERFACE;
use php2rs_rustfony_security_bundle::dependency_injection::security::access_token::{
    CasTokenHandlerFactory, OAuth2TokenHandlerFactory, OidcTokenHandlerFactory,
    OidcUserInfoTokenHandlerFactory, ServiceTokenHandlerFactory,
};
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::{
    AccessTokenFactory, AuthenticatorFactoryInterface,
};
use symfony_security_http::access_token::oidc::oidc_token_handler::DiscoveryCache;
use symfony_security_http::access_token::oidc::{OidcTokenHandler, OidcTokenHandlerOptions};
use symfony_security_http::access_token::oidc::jose::AlgorithmManager;
use symfony_config::definition::Processor;

use crate::definitions::{
    Failure, INVALID_CONFIGURATION_EXCEPTION, assert_fails, at, create as create_authenticator,
    definition, has, id, item, maybe, union,
};

const JWKSET: &str = r#"{"keys":[{"kty":"EC","crv":"P-256","x":"FtgMtrsKDboRO-Zo0XC7tDJTATHVmwuf9GK409kkars","y":"rWDE0ERU2SfwGYCo1DWWdgFEbZ0MiAXLRBBOzBgs_jY","d":"4G7bRIiKih0qrFxc0dtvkHUll19tTyctoCR3eIbOrO0"},{"kty":"EC","crv":"P-256","x":"0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4","y":"KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo","d":"iA_TV2zvftni_9aFAQwFO_9aypfJFCSpcCyevDvz220"}]}"#;

const USER_INFO_URI: &str = "https://www.example.com/realms/demo/protocol/openid-connect/userinfo";

/// `createContainerBuilder()`, with the classes of the test's packages.
fn container() -> ContainerBuilder {
    let mut classes = ClassRegistry::new();
    classes
        .add_class(ClassMetadata::interface(JOSE_ALGORITHM))
        .add_class(ClassMetadata::interface(HTTP_CLIENT_INTERFACE))
        .add_class(ClassMetadata::interface(CACHE_INTERFACE))
        .add_class(ClassMetadata::class(OIDC_TOKEN_GENERATE_COMMAND));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(classes));
    container
        .set_parameter(
            "security.access_token.resource_metadata_paths",
            PhpArray::new(),
        )
        .unwrap();
    container
        .register(
            "security.authenticator.access_token.protected_resource_metadata_controller",
            Some(
                "Symfony\\Bundle\\SecurityBundle\\Controller\\ProtectedResourceMetadataController",
            ),
        )
        .unwrap()
        .set_arguments(php_array![PhpArray::new()]);
    container
}

/// `createTokenHandlerFactories()`.
fn factory() -> AccessTokenFactory {
    AccessTokenFactory::new(vec![
        Arc::new(ServiceTokenHandlerFactory),
        Arc::new(OidcUserInfoTokenHandlerFactory),
        Arc::new(OidcTokenHandlerFactory),
        Arc::new(CasTokenHandlerFactory),
        Arc::new(OAuth2TokenHandlerFactory),
    ])
}

/// `processConfig($config, $factory)`.
fn process_config(config: PhpArray, factory: &AccessTokenFactory) -> Result<PhpArray, String> {
    let node_definition =
        symfony_config::definition::builder::ArrayNodeDefinition::new("access_token");
    factory.add_configuration(&node_definition).unwrap();
    let node = node_definition.get_node(false).unwrap();
    node.normalize(Value::Array(config))
        .and_then(|normalized| node.finalize(normalized))
        .map(|v| v.as_array().cloned().unwrap())
        .map_err(|e| {
            assert!(e.class().is_invalid_configuration(), "{e:?}");
            String::from_utf8_lossy(e.get_message()).into_owned()
        })
}

/// `$factory->createAuthenticator($container, 'firewall1', $finalizedConfig, 'userprovider')`.
fn create(config: PhpArray) -> ContainerBuilder {
    let mut container = container();
    let factory = factory();
    let finalized_config = process_config(config, &factory).unwrap();
    factory
        .create_authenticator(
            &mut container,
            "firewall1",
            &finalized_config,
            Some("userprovider"),
        )
        .unwrap();
    container
}

/// A value with its definitions and references spelled out, for
/// `assertEquals()`.
fn norm(value: &Value) -> Value {
    if let Some(definition) = Definition::from_value(value) {
        return Value::Array(php_array![
            "parent" => definition.parent().map_or(Value::Null, Value::from),
            "class" => definition.class().map_or(Value::Null, Value::from),
            "factory" => norm(&definition.factory()),
            "arguments" => norm(&Value::Array(definition.arguments())),
        ]);
    }
    if let Some(reference) = Reference::from_value(value) {
        return Value::from(format!("@{}", reference.id()));
    }
    match value {
        // assertEquals() compares arrays by their pairs, in any order.
        Value::Array(array) => {
            let mut pairs: Vec<(Key, Value)> = array
                .iter()
                .map(|(key, value)| (key.clone(), norm(value)))
                .collect();
            pairs.sort_by_key(|(key, _)| key.bytes().into_owned());
            let mut out = PhpArray::new();
            for (key, value) in pairs {
                out.insert(key, value);
            }
            Value::Array(out)
        }
        value => value.clone(),
    }
}

/// `new ChildDefinition($parent)` with its arguments replaced.
fn child(parent: &str, arguments: &[(i64, Value)]) -> Definition {
    let definition = Definition::child(parent);
    for (index, argument) in arguments {
        definition
            .replace_argument(*index, argument.clone())
            .unwrap();
    }
    definition
}

/// `$container->getDefinition('security.access_token_handler.firewall1')`.
fn handler(container: &ContainerBuilder) -> Definition {
    container
        .get_definition("security.access_token_handler.firewall1")
        .unwrap()
}

/// `assertEquals($expected, ...->getArguments())`.
fn assert_arguments(container: &ContainerBuilder, expected: PhpArray) {
    assert_eq!(
        norm(&Value::Array(handler(container).arguments())),
        norm(&Value::Array(expected))
    );
}

/// `assertEquals($expected, ...->getMethodCalls())`.
fn assert_method_calls(container: &ContainerBuilder, expected: PhpArray) {
    assert_eq!(
        norm(&Value::Array(handler(container).method_calls())),
        norm(&Value::Array(expected))
    );
}

fn oidc_config(extra: &PhpArray) -> PhpArray {
    let mut oidc = php_array![
        "algorithms" => php_array!["RS256", "ES256"],
        "issuers" => php_array!["https://www.example.com"],
        "audience" => "audience",
        "enforce_at_jwt_type" => false,
    ];
    for (key, value) in extra.iter() {
        oidc.insert(key.clone(), value.clone());
    }
    php_array!["token_handler" => php_array!["oidc" => oidc]]
}

fn assert_has_authenticator_and_handler(container: &ContainerBuilder) {
    assert!(container.has_definition("security.authenticator.access_token.firewall1"));
    assert!(container.has_definition("security.access_token_handler.firewall1"));
}

#[test]
fn testBasicServiceConfiguration() {
    let container = create(php_array![
        "token_handler" => "in_memory_token_handler_service_id",
        "success_handler" => "success_handler_service_id",
        "failure_handler" => "failure_handler_service_id",
        "token_extractors" => php_array!["BAR", "FOO"],
    ]);

    assert!(container.has_definition("security.authenticator.access_token.firewall1"));
}

#[test]
fn testDefaultTokenHandlerConfiguration() {
    let container = create(php_array!["token_handler" => "in_memory_token_handler_service_id"]);

    assert_has_authenticator_and_handler(&container);
}

#[test]
fn testIdTokenHandlerConfiguration() {
    let container = create(php_array![
        "token_handler" => php_array!["id" => "in_memory_token_handler_service_id"],
    ]);

    assert_has_authenticator_and_handler(&container);
}

#[test]
fn testCasTokenHandlerConfiguration() {
    let container = create(php_array![
        "token_handler" => php_array!["cas" => php_array![
            "validation_url" => "https://www.example.com/cas/validate",
        ]],
    ]);

    assert!(container.has_definition("security.access_token_handler.firewall1"));

    let arguments = handler(&container).arguments();
    let argument = |i: i64| arguments.get(&Key::Int(i)).unwrap().clone();
    assert_eq!(norm(&argument(0)), Value::from("@request_stack"));
    assert_eq!(
        argument(1),
        Value::from("https://www.example.com/cas/validate")
    );
    assert_eq!(argument(2), Value::from("cas"));
    assert!(argument(3).is_null());
}

#[test]
fn testCasTokenHandlerConfigurationIsNotSharedBetweenFirewalls() {
    let mut container = container();
    let factory = factory();
    for (firewall, cas) in [
        (
            "firewall1",
            php_array![
                "validation_url" => "https://www.example.com/cas/validate",
                "prefix" => "prefix1",
                "http_client" => "http_client1",
            ],
        ),
        (
            "firewall2",
            php_array!["validation_url" => "https://www.example.org/cas/validate"],
        ),
    ] {
        let config = php_array!["token_handler" => php_array!["cas" => cas]];
        let config = process_config(config, &factory).unwrap();
        factory
            .create_authenticator(&mut container, firewall, &config, Some("userprovider"))
            .unwrap();
    }

    let arguments = |id: &str| {
        norm(&Value::Array(
            container.get_definition(id).unwrap().arguments(),
        ))
    };
    assert_eq!(
        arguments("security.access_token_handler.firewall1"),
        Value::Array(php_array![
            "@request_stack",
            "https://www.example.com/cas/validate",
            "prefix1",
            "@http_client1",
        ])
    );
    assert_eq!(
        arguments("security.access_token_handler.firewall2"),
        Value::Array(php_array![
            "@request_stack",
            "https://www.example.org/cas/validate",
            "cas",
            Value::Null,
        ])
    );
}

/// `expectException(InvalidConfigurationException::class)` and
/// `expectExceptionMessage($message)` (the message contains the text)
/// on `processConfig($config, $factory)`.
fn assert_invalid(config: PhpArray, message: &str) {
    let error = process_config(config, &factory()).unwrap_err();
    assert!(error.contains(message), "{error}");
}

#[test]
fn testInvalidOidcTokenHandlerConfigurationKeyMissing() {
    assert_invalid(
        php_array![
            "token_handler" => php_array!["oidc" => php_array![
                "algorithms" => php_array!["RS256"],
                "issuers" => php_array!["https://www.example.com"],
                "audience" => "audience",
            ]],
        ],
        "You must set either \"discovery\" or \"keyset\".",
    );
}

#[test]
fn testInvalidOidcTokenHandlerConfigurationMissingEncryptionKeyset() {
    assert_invalid(
        oidc_config(&php_array![
            "keyset" => JWKSET,
            "encryption" => php_array![
                "enabled" => true,
                "algorithms" => php_array!["RSA-OAEP", "RSA1_5"],
            ],
        ]),
        "The child config \"keyset\" under \"access_token.token_handler.oidc.encryption\" must be configured: JSON-encoded JWKSet used to decrypt the token (must contain a list of valid private keys).",
    );
}

#[test]
fn testInvalidOidcTokenHandlerConfigurationMissingAlgorithm() {
    assert_invalid(
        oidc_config(&php_array![
            "keyset" => JWKSET,
            "encryption" => php_array![
                "enabled" => true,
                "keyset" => JWKSET,
                "algorithms" => PhpArray::new(),
            ],
        ]),
        "The path \"access_token.token_handler.oidc.encryption.algorithms\" should have at least 1 element(s) defined.",
    );
}

#[test]
fn testMultipleTokenHandlersSet() {
    assert_invalid(
        php_array![
            "token_handler" => php_array![
                "id" => "in_memory_token_handler_service_id",
                "oidc_user_info" => USER_INFO_URI,
            ],
        ],
        "You cannot configure multiple token handlers.",
    );
}

#[test]
fn testNoTokenHandlerSet() {
    assert_invalid(
        php_array!["token_handler" => PhpArray::new()],
        "You must set a token handler.",
    );
}

#[test]
fn testNoExtractorsDefined() {
    assert_invalid(
        php_array![
            "token_handler" => "in_memory_token_handler_service_id",
            "success_handler" => "success_handler_service_id",
            "failure_handler" => "failure_handler_service_id",
            "token_extractors" => PhpArray::new(),
        ],
        "The path \"access_token.token_extractors\" should have at least 1 element(s) defined.",
    );
}

#[test]
fn testNoHandlerDefined() {
    assert_invalid(
        php_array![
            "success_handler" => "success_handler_service_id",
            "failure_handler" => "failure_handler_service_id",
        ],
        "The child config \"token_handler\" under \"access_token\" must be configured.",
    );
}

#[test]
fn testOidcTokenHandlerConfigurationWithMultipleAlgorithms() {
    let container = create(oidc_config(&php_array!["keyset" => JWKSET]));

    assert_has_authenticator_and_handler(&container);

    assert_arguments(
        &container,
        php_array![
            "index_0" => child(
                "security.access_token_handler.oidc.signature",
                &[(0, Value::Array(php_array!["RS256", "ES256"]))]
            ),
            "index_1" => child(
                "security.access_token_handler.oidc.jwkset",
                &[(0, Value::from(JWKSET))]
            ),
            "index_2" => "audience",
            "index_3" => php_array!["https://www.example.com"],
            "index_4" => "sub",
            "index_7" => 0,
            "index_8" => false,
        ],
    );
}

#[test]
fn testOidcTokenHandlerConfigurationWithEncryption() {
    let container = create(oidc_config(&php_array![
        "keyset" => JWKSET,
        "encryption" => php_array![
            "enabled" => true,
            "keyset" => JWKSET,
            "algorithms" => php_array!["RSA-OAEP", "RSA1_5"],
        ],
    ]));

    assert_has_authenticator_and_handler(&container);
}

/// The expected arguments and `enableDiscovery` call of the discovery
/// tests.
fn assert_discovery(container: &ContainerBuilder, base_uris: &[&str]) {
    assert_arguments(
        container,
        php_array![
            "index_0" => child(
                "security.access_token_handler.oidc.signature",
                &[(0, Value::Array(php_array!["RS256", "ES256"]))]
            ),
            "index_1" => Value::Null,
            "index_2" => "audience",
            "index_3" => php_array!["https://www.example.com"],
            "index_4" => "sub",
            "index_7" => 0,
            "index_8" => false,
        ],
    );
    let clients = PhpArray::list(base_uris.iter().map(|uri| {
        Value::from(child(
            "security.access_token_handler.oidc_discovery.http_client",
            &[(0, Value::Array(php_array!["base_uri" => *uri]))],
        ))
    }));
    assert_method_calls(
        container,
        php_array![php_array![
            "enableDiscovery",
            php_array![
                Reference::new("oidc_cache"),
                clients,
                "security.access_token_handler.firewall1.oidc_configuration",
                true,
            ],
        ]],
    );
}

#[test]
fn testOidcTokenHandlerConfigurationWithDiscovery() {
    let container = create(oidc_config(&php_array![
        "discovery" => php_array![
            "base_uri" => "https://www.example.com/realms/demo/",
            "cache" => php_array!["id" => "oidc_cache"],
        ],
    ]));

    assert_has_authenticator_and_handler(&container);
    assert_discovery(&container, &["https://www.example.com/realms/demo/"]);
}

#[test]
fn testOidcTokenHandlerConfigurationWithMultipleDiscoveryBaseUri() {
    let container = create(oidc_config(&php_array![
        "discovery" => php_array![
            "base_uri" => php_array![
                "https://www.example.com/realms/demo/",
                "https://www.api.com/realms/api/",
            ],
            "cache" => php_array!["id" => "oidc_cache"],
        ],
    ]));

    assert_has_authenticator_and_handler(&container);
    assert_discovery(
        &container,
        &[
            "https://www.example.com/realms/demo/",
            "https://www.api.com/realms/api/",
        ],
    );
}

#[test]
fn testOidcTokenHandlerConfigurationWithDiscoveryAndEncryption() {
    let jwkset = r#"{"keys":[{"kty":"EC","crv":"P-256","x":"FtgMtrsKDboRO-Zo0XC7tDJTATHVmwuf9GK409kkars","y":"rWDE0ERU2SfwGYCo1DWWdgFEbZ0MiAXLRBBOzBgs_jY","d":"4G7bRIiKih0qrFxc0dtvkHUll19tTyctoCR3eIbOrO0"}]}"#;
    let container = create(php_array![
        "token_handler" => php_array!["oidc" => php_array![
            "discovery" => php_array![
                "base_uri" => "https://www.example.com/realms/demo/",
                "cache" => php_array!["id" => "oidc_cache"],
            ],
            "algorithms" => php_array!["RS256", "ES256"],
            "issuers" => php_array!["https://www.example.com"],
            "audience" => "audience",
            "encryption" => php_array![
                "enabled" => true,
                "enforce" => true,
                "keyset" => jwkset,
                "algorithms" => php_array!["ECDH-ES", "A128GCM"],
            ],
        ]],
    ]);

    let calls = handler(&container).method_calls();
    let call = |name: &str| {
        calls
            .values()
            .filter_map(Value::as_array)
            .find(|call| call.get(&Key::Int(0)) == Some(&Value::from(name)))
            .and_then(|call| call.get(&Key::Int(1)).cloned())
    };
    assert!(call("enableDiscovery").is_some());
    assert_eq!(
        norm(&call("enableJweSupport").unwrap()),
        norm(&Value::Array(php_array![
            child(
                "security.access_token_handler.oidc.jwkset",
                &[(0, Value::from(jwkset))]
            ),
            child(
                "security.access_token_handler.oidc.encryption",
                &[(0, Value::Array(php_array!["ECDH-ES", "A128GCM"]))]
            ),
            true,
        ]))
    );
}

/// `enableDiscovery()`'s parameters: cache, clients, cache key, key
/// usage verification.
const ENABLE_DISCOVERY_PARAMETERS: usize = 4;

#[rstest]
#[case::enforced(true)]
#[case::not_enforced(false)]
fn testOidcTokenHandlerEnableDiscoveryArgsMatchMethodSignature(
    #[case] enforce_key_usage_verification: bool,
) {
    let container = create(php_array![
        "token_handler" => php_array!["oidc" => php_array![
            "discovery" => php_array![
                "base_uri" => "https://www.example.com/realms/demo/",
                "cache" => php_array!["id" => "oidc_cache"],
                "enforce_key_usage_verification" => enforce_key_usage_verification,
            ],
            "algorithms" => php_array!["RS256"],
            "issuers" => php_array!["https://www.example.com"],
            "audience" => "audience",
        ]],
    ]);

    let method_calls = handler(&container).method_calls();
    let call = method_calls.get(&Key::Int(0)).unwrap().as_array().unwrap();
    assert_eq!(
        call.get(&Key::Int(0)),
        Some(&Value::from("enableDiscovery"))
    );

    let call_args = call.get(&Key::Int(1)).unwrap().as_array().unwrap().clone();
    assert!(
        call_args.len() <= ENABLE_DISCOVERY_PARAMETERS,
        "Recorded enableDiscovery call must not pass more arguments than the method accepts."
    );

    let mut handler = OidcTokenHandler::new(
        AlgorithmManager::new(Vec::new()),
        None,
        vec!["audience".to_owned()],
        vec!["https://www.example.com".to_owned()],
        OidcTokenHandlerOptions {
            enforce_at_jwt_type: Some(false),
            ..OidcTokenHandlerOptions::default()
        },
    )
    .unwrap();
    let cache: Arc<dyn DiscoveryCache> = Arc::new(ArrayAdapter::new());
    let http_client: Arc<dyn HttpClientInterface> = Arc::new(MockHttpClient::new(
        ResponseFactory::sequence(Vec::new()),
        None,
    ));
    let arg = |i: i64| call_args.get(&Key::Int(i)).unwrap().clone();
    handler.enable_discovery(
        &cache,
        vec![(None, http_client)],
        &arg(2).to_php_string().unwrap().to_string_lossy(),
        arg(3).is_truthy(),
    );

    assert_eq!(
        handler.enforce_key_usage_verification(),
        enforce_key_usage_verification
    );
}

#[test]
fn testOidcUserInfoTokenHandlerConfigurationWithExistingClient() {
    let container = create(php_array![
        "token_handler" => php_array!["oidc_user_info" => php_array![
            "base_uri" => USER_INFO_URI,
            "client" => "oidc.client",
        ]],
    ]);

    assert_has_authenticator_and_handler(&container);

    let client = child(
        "security.access_token_handler.oidc_user_info.http_client",
        &[(0, Value::Array(php_array!["base_uri" => USER_INFO_URI]))],
    );
    client.set_factory(Value::Array(php_array![
        Reference::new("oidc.client"),
        "withOptions"
    ]));
    assert_arguments(
        &container,
        php_array!["index_0" => client, "index_2" => "sub"],
    );
}

#[rstest]
#[case::array(Value::Array(php_array!["base_uri" => USER_INFO_URI]))]
#[case::string(Value::from(USER_INFO_URI))]
fn testOidcUserInfoTokenHandlerConfigurationWithBaseUri(#[case] configuration: Value) {
    let container =
        create(php_array!["token_handler" => php_array!["oidc_user_info" => configuration]]);

    assert_has_authenticator_and_handler(&container);

    assert_arguments(
        &container,
        php_array![
            "index_0" => child(
                "security.access_token_handler.oidc_user_info.http_client",
                &[(0, Value::Array(php_array!["base_uri" => USER_INFO_URI]))]
            ),
            "index_2" => "sub",
        ],
    );
}

#[test]
fn testOidcUserInfoTokenHandlerConfigurationWithDiscovery() {
    let container = create(php_array![
        "token_handler" => php_array!["oidc_user_info" => php_array![
            "discovery" => php_array!["cache" => php_array!["id" => "oidc_cache"]],
            "base_uri" => USER_INFO_URI,
        ]],
    ]);

    assert_has_authenticator_and_handler(&container);

    assert_arguments(
        &container,
        php_array![
            "index_0" => child(
                "security.access_token_handler.oidc_user_info.http_client",
                &[(0, Value::Array(php_array!["base_uri" => USER_INFO_URI]))]
            ),
            "index_2" => "sub",
        ],
    );
    assert_method_calls(
        &container,
        php_array![php_array![
            "enableDiscovery",
            php_array![
                Reference::new("oidc_cache"),
                "security.access_token_handler.firewall1.oidc_configuration",
            ],
        ]],
    );
}

#[test]
fn testOAuth2TokenHandlerConfiguration() {
    let container = create(php_array!["token_handler" => php_array!["oauth2" => true]]);

    assert_has_authenticator_and_handler(&container);
}

#[test]
fn testOidcTokenGenerator() {
    let container = create(oidc_config(&php_array!["keyset" => JWKSET]));

    assert!(container.has_definition("security.access_token_handler.oidc.command.generate"));
    let command = container
        .get_definition("security.access_token_handler.oidc.command.generate")
        .unwrap();
    assert!(command.has_method_call("addGenerator"));
    assert_eq!(
        norm(&Value::Array(command.arguments())),
        norm(&Value::Array(php_array![Reference::new("clock")]))
    );
}

#[test]
fn testOidcTokenGeneratorCommandWithNoTokenHandler() {
    let container = create(php_array![
        "token_handler" => php_array!["oidc_user_info" => php_array![
            "base_uri" => USER_INFO_URI,
            "client" => "oidc.client",
        ]],
    ]);

    assert!(!container.has_definition("security.access_token_handler.oidc.command.generate"));
}

/// `processConfig($config, $factory)`, with what it throws.
fn process(config: PhpArray, factory: &AccessTokenFactory) -> Result<PhpArray, Failure> {
    crate::definitions::process(factory, "access_token", config)
}

#[test]
fn testOidcTokenHandlerConfigurationDefaultsToRs256() {
    let config = php_array![
        "token_handler" => php_array![
            "oidc" => php_array![
                "issuers" => php_array!["https://www.example.com"],
                "audience" => "audience",
                "keyset" => "keyset",
            ],
        ],
    ];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    assert_eq!(
        at(
            &at(&item(&finalized_config, "token_handler"), "oidc"),
            "algorithms"
        ),
        Value::Array(php_array!["RS256"])
    );
}

#[test]
fn testOidcTokenHandlerConfigurationWithSeveralAudiences() {
    let mut container = container();
    let config = php_array![
        "token_handler" => php_array![
            "oidc" => php_array![
                "enforce_at_jwt_type" => true,
                "issuers" => php_array!["https://www.example.com"],
                "audience" => php_array!["https://api.example.com", "https://admin.example.com"],
                "keyset" => "{\"keys\":[]}",
            ],
        ],
    ];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .argument(2)
            .unwrap(),
        Value::Array(php_array![
            "https://api.example.com",
            "https://admin.example.com"
        ])
    );
}

#[test]
fn testOidcTokenHandlerDiscoveryCachesInTheDiscoveryPoolByDefault() {
    let mut container = container();
    let config = php_array![
        "token_handler" => php_array![
            "oidc" => php_array![
                "enforce_at_jwt_type" => false,
                "discovery" => php_array!["base_uri" => "https://www.example.com/realms/demo/"],
                "issuers" => php_array!["https://www.example.com"],
                "audience" => "audience",
            ],
        ],
    ];
    let factory = factory();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &process(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let call = item(
        &container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .method_calls(),
        0,
    );
    let (method, arguments) = (at(&call, 0), at(&call, 1));
    assert_eq!(method, Value::from("enableDiscovery"));
    assert_eq!(id(&at(&arguments, 0)), "cache.security.discovery");
}

#[test]
fn testOidcTokenHandlerDiscoveryLeavesTheIssuersToTheDiscoveryDocumentsByDefault() {
    let mut container = container();
    let config = php_array![
        "token_handler" => php_array![
            "oidc" => php_array![
                "enforce_at_jwt_type" => false,
                "discovery" => php_array![
                    "base_uri" => "https://www.example.com/realms/demo/",
                    "check_issuer" => true,
                ],
                "audience" => "audience",
            ],
        ],
    ];
    let factory = factory();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &process(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .argument(3)
            .unwrap(),
        Value::Array(PhpArray::new())
    );
}

#[test]
fn testOidcTokenHandlerRequiresIssuersWithoutDiscovery() {
    let config = php_array![
        "token_handler" => php_array![
            "oidc" => php_array![
                "enforce_at_jwt_type" => false,
                "keyset" => "keyset",
                "audience" => "audience",
            ],
        ],
    ];
    assert_fails(
        || {
            process(config, &factory())?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "Invalid configuration for path ",
            "\"access_token.token_handler.oidc\": You must set \"issuers\" ",
            "when \"discovery\" is not set."
        ),
    );
}

#[rstest]
#[case::omitted(PhpArray::new(), php_array![
    0 => "https://my-idp.example.com/",
    1 => "https://login.microsoftonline.com/tenant-id/",
])]
#[case::disabled(php_array!["check_issuer" => false], php_array![
    0 => "https://my-idp.example.com/",
    1 => "https://login.microsoftonline.com/tenant-id/",
])]
#[case::is_null(php_array!["check_issuer" => Value::Null], php_array![
    0 => "https://my-idp.example.com/",
    1 => "https://login.microsoftonline.com/tenant-id/",
])]
#[case::enabled(php_array!["check_issuer" => true], php_array![
    "https://my-idp.example.com/" => "https://my-idp.example.com/",
    "https://login.microsoftonline.com/tenant-id/" => "https://login.microsoftonline.com/tenant-id/",
])]
#[case::a_map(php_array![
    "check_issuer" => php_array![
        "https://login.microsoftonline.com/tenant-id/" => "https://sts.windows.net/tenant-id/",
    ],
], php_array![
    "https://my-idp.example.com/" => "https://my-idp.example.com/",
    "https://sts.windows.net/tenant-id/" => "https://login.microsoftonline.com/tenant-id/",
])]
#[case::a_map_keyed_by_a_url_with_a_dash(php_array![
    "check_issuer" => php_array!["https://my-idp.example.com/" => "https://issuer.example.com"],
], php_array![
    "https://issuer.example.com" => "https://my-idp.example.com/",
    "https://login.microsoftonline.com/tenant-id/" => "https://login.microsoftonline.com/tenant-id/",
])]
#[case::an_empty_map(php_array!["check_issuer" => PhpArray::new()], php_array![
    "https://my-idp.example.com/" => "https://my-idp.example.com/",
    "https://login.microsoftonline.com/tenant-id/" => "https://login.microsoftonline.com/tenant-id/",
])]
fn testOidcTokenHandlerDiscoveryKeysTheClientsByTheIssuerTheyMustAnnounce(
    #[case] discovery: PhpArray,
    #[case] expected_base_uris: PhpArray,
) {
    let mut container = container();
    let config = php_array![
        "token_handler" => php_array![
            "oidc" => php_array![
                "enforce_at_jwt_type" => false,
                "discovery" => union(discovery, &php_array![
                    "base_uri" => php_array![
                        "https://my-idp.example.com/",
                        "https://login.microsoftonline.com/tenant-id/",
                    ],
                    "cache" => php_array!["id" => "oidc_cache"],
                ]),
                "issuers" => php_array!["https://my-idp.example.com/", "https://sts.windows.net/tenant-id/"],
                "audience" => "audience",
            ],
        ],
    ];
    let factory = factory();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &process(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let method_calls = container
        .get_definition("security.access_token_handler.firewall1")
        .unwrap()
        .method_calls();
    assert_eq!(
        at(&item(&method_calls, 0), 0),
        Value::from("enableDiscovery")
    );
    let mut base_uris = PhpArray::new();
    for (issuer, client) in at(&at(&item(&method_calls, 0), 1), 1).as_array().unwrap() {
        base_uris.insert(
            issuer.clone(),
            at(&definition(client).argument(0).unwrap(), "base_uri"),
        );
    }
    assert_eq!(base_uris, expected_base_uris);
}

#[test]
fn testOidcTokenHandlerDiscoveryIssuerChecksAreMergedByBaseUri() {
    let node_definition =
        symfony_config::definition::builder::ArrayNodeDefinition::new("access_token");
    factory().add_configuration(&node_definition).unwrap();
    let config = Processor.process(&node_definition.get_node(false).unwrap(), &php_array![
    php_array!["token_handler" => php_array!["oidc" => php_array![
        "enforce_at_jwt_type" => false,
        "discovery" => php_array![
            "base_uri" => php_array!["https://my-idp.example.com/", "https://login.microsoftonline.com/tenant-id/"],
            "cache" => php_array!["id" => "oidc_cache"],
            "check_issuer" => php_array!["https://my-idp.example.com/" => "https://issuer.example.com"],
        ],
        "issuers" => php_array!["https://issuer.example.com", "https://sts.windows.net/tenant-id/"],
        "audience" => "audience",
    ]]],
    php_array!["token_handler" => php_array!["oidc" => php_array![
        "discovery" => php_array![
            "check_issuer" => php_array!["https://login.microsoftonline.com/tenant-id/" => "https://sts.windows.net/tenant-id/"],
        ],
    ]]],
]).unwrap();
    assert_eq!(
        at(
            &at(&at(&item(&config, "token_handler"), "oidc"), "discovery"),
            "check_issuer"
        ),
        Value::Array(php_array![
            "https://my-idp.example.com/" => "https://issuer.example.com",
            "https://login.microsoftonline.com/tenant-id/" => "https://sts.windows.net/tenant-id/",
        ])
    );
}

#[test]
fn testOidcTokenHandlerDiscoveryRejectsAnIssuerCheckForAnotherUri() {
    let config = php_array![
        "token_handler" => php_array![
            "oidc" => php_array![
                "enforce_at_jwt_type" => false,
                "discovery" => php_array![
                    "base_uri" => "https://login.microsoftonline.com/tenant-id/",
                    "cache" => php_array!["id" => "oidc_cache"],
                    "check_issuer" => php_array![
                        "https://login.microsoftonline.com/other-tenant-id/" => "https://sts.windows.net/tenant-id/",
                    ],
                ],
                "issuers" => php_array!["https://sts.windows.net/tenant-id/"],
                "audience" => "audience",
            ],
        ],
    ];
    assert_fails(
        || {
            process(config, &factory())?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "Invalid configuration for path ",
            "\"access_token.token_handler.oidc.discovery\": The ",
            "\"check_issuer\" option lists ",
            "\"https://login.microsoftonline.com/other-tenant-id/\", which ",
            "is not a \"base_uri\"."
        ),
    );
}

#[test]
fn testOidcTokenHandlerDiscoveryRejectsAnIssuerExpectedFromSeveralBaseUris() {
    let config = php_array![
        "token_handler" => php_array![
            "oidc" => php_array![
                "enforce_at_jwt_type" => false,
                "discovery" => php_array![
                    "base_uri" => php_array!["https://my-idp.example.com/", "https://my-idp.example.com/v2/"],
                    "cache" => php_array!["id" => "oidc_cache"],
                    "check_issuer" => php_array!["https://my-idp.example.com/v2/" => "https://my-idp.example.com"],
                ],
                "issuers" => php_array!["https://my-idp.example.com/"],
                "audience" => "audience",
            ],
        ],
    ];
    assert_fails(
        || {
            process(config, &factory())?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "Invalid configuration for path ",
            "\"access_token.token_handler.oidc.discovery\": The ",
            "\"check_issuer\" option expects the issuer ",
            "\"https://my-idp.example.com\" from more than one \"base_uri\"."
        ),
    );
}

#[test]
fn testOidcUserInfoTokenHandlerDiscoveryCachesInTheDiscoveryPoolByDefault() {
    let mut container = container();
    let config = php_array![
        "token_handler" => php_array![
            "oidc_user_info" => php_array![
                "discovery" => PhpArray::new(),
                "base_uri" => "https://www.example.com/realms/demo/",
            ],
        ],
    ];
    let factory = factory();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &process(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        norm(&Value::Array(
            container
                .get_definition("security.access_token_handler.firewall1")
                .unwrap()
                .method_calls()
        )),
        norm(&Value::Array(php_array![php_array![
            "enableDiscovery",
            php_array![
                Value::from(Reference::new("cache.security.discovery")),
                "security.access_token_handler.firewall1.oidc_configuration",
            ],
        ],]))
    );
}

#[test]
fn testOAuth2TokenHandlerConfigurationWithAScopedClient() {
    let mut container = container();
    let config = php_array![
        "token_handler" => php_array![
            "oauth2" => php_array![
                "http_client" => "oauth2.introspection",
                "audience" => "https://api.example.com",
                "issuer" => "https://www.example.com",
                "claim" => "username",
                "allowed_time_drift" => 5,
                "cache" => php_array!["id" => "oauth2_cache"],
            ],
        ],
    ];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    let definition = container
        .get_definition("security.access_token_handler.firewall1")
        .unwrap();
    assert_eq!(
        norm(&Value::Array(definition.arguments())),
        norm(&Value::Array(php_array![
            "index_0" => Value::from(Reference::new("oauth2.introspection")),
            "index_2" => "https://api.example.com",
            "index_3" => "https://www.example.com",
            "index_4" => "username",
            "index_6" => 5,
        ]))
    );
    assert_eq!(
        norm(&Value::Array(definition.method_calls())),
        norm(&Value::Array(php_array![php_array![
            "enableCache",
            php_array![
                Value::from(Reference::new("oauth2_cache")),
                "security.access_token_handler.firewall1.introspection.",
                60,
            ],
        ],]))
    );
}

#[test]
fn testOAuth2TokenHandlerConfigurationWithSeveralAudiences() {
    let mut container = container();
    let config = php_array![
        "token_handler" => php_array![
            "oauth2" => php_array![
                "audience" => php_array!["https://api.example.com", "https://admin.example.com"],
            ],
        ],
    ];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .argument(2)
            .unwrap(),
        Value::Array(php_array![
            "https://api.example.com",
            "https://admin.example.com"
        ])
    );
}

#[test]
fn testOAuth2TokenHandlerConfigurationWithASignedResponse() {
    let mut container = container();
    let config = php_array![
        "token_handler" => php_array![
            "oauth2" => php_array![
                "audience" => "https://api.example.com",
                "issuer" => "https://www.example.com",
                "response_signature" => php_array![
                    "enabled" => true,
                    "algorithms" => php_array!["RS256"],
                    "keyset" => "{\"keys\":[]}",
                ],
            ],
        ],
    ];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        norm(&Value::Array(
            container
                .get_definition("security.access_token_handler.firewall1")
                .unwrap()
                .method_calls()
        )),
        norm(&Value::Array(php_array![php_array![
            "enableSignedResponse",
            php_array![
                Value::from(
                    Definition::child("security.access_token_handler.oidc.signature")
                        .replace_argument(0, php_array!["RS256"])
                        .unwrap()
                ),
                Value::from(
                    Definition::child("security.access_token_handler.oidc.jwkset")
                        .replace_argument(0, "{\"keys\":[]}")
                        .unwrap()
                ),
                true,
            ],
        ],]))
    );
    assert!(
        !container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .tags()
            .contains_key(&Key::from("kernel.reset"))
    );
}

#[test]
fn testOAuth2TokenHandlerConfigurationWithASignedResponseDiscovery() {
    let mut container = container();
    let config = php_array![
        "token_handler" => php_array![
            "oauth2" => php_array![
                "audience" => "https://api.example.com",
                "issuer" => "https://www.example.com",
                "response_signature" => php_array!["discovery" => true],
            ],
        ],
    ];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    let call = item(
        &container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .method_calls(),
        1,
    );
    let (method, arguments) = (at(&call, 0), at(&call, 1));
    assert_eq!(method, Value::from("enableSignedResponseDiscovery"));
    assert_eq!(id(&at(&arguments, 0)), "cache.security.discovery");
    assert_eq!(
        container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .tag("kernel.reset"),
        php_array![php_array!["method" => "reset", "on_invalid" => "ignore"]]
    );
}

#[test]
fn testOAuth2TokenHandlerConfigurationWithASignedResponseDisabled() {
    let mut container = container();
    let config = php_array![
        "token_handler" => php_array![
            "oauth2" => php_array!["http_client" => "oauth2.client", "response_signature" => false],
        ],
    ];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .method_calls(),
        PhpArray::new()
    );
}

#[test]
fn testOAuth2TokenHandlerConfigurationSignedResponseDefaultsToRs256() {
    let config = php_array![
        "token_handler" => php_array![
            "oauth2" => php_array![
                "http_client" => "oauth2.client",
                "issuer" => "https://authorization-server.example.com/",
                "audience" => "https://api.example.com",
                "response_signature" => php_array!["enabled" => true, "keyset" => "{\"keys\":[]}"],
            ],
        ],
    ];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    assert_eq!(
        at(
            &at(
                &at(&item(&finalized_config, "token_handler"), "oauth2"),
                "response_signature"
            ),
            "algorithms"
        ),
        Value::Array(php_array!["RS256"])
    );
}

#[test]
fn testOAuth2TokenHandlerConfigurationWithASignedResponseAndNoIssuer() {
    let config = php_array![
        "token_handler" => php_array![
            "oauth2" => php_array![
                "audience" => "https://api.example.com",
                "response_signature" => php_array![
                    "enabled" => true,
                    "algorithms" => php_array!["RS256"],
                    "keyset" => "{\"keys\":[]}",
                ],
            ],
        ],
    ];
    assert_fails(
        || {
            process(config, &factory())?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The \"issuer\" and \"audience\" options of the \"oauth2\" token ",
            "handler are required when \"response_signature\" is enabled: ",
            "RFC 9701 §5 makes \"iss\" and \"aud\" mandatory claims of the ",
            "response."
        ),
    );
}

#[test]
fn testOAuth2TokenHandlerConfigurationWithAClientAsAString() {
    let mut container = container();
    let config = php_array!["token_handler" => php_array!["oauth2" => "oauth2.introspection"]];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .argument(0)
            .unwrap()),
        "oauth2.introspection"
    );
}

#[test]
fn testTheTokensOfAFirewallAreBearerTokensByDefault() {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array!["token_handler" => "in_memory_token_handler_service_id"],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    assert!(
        container
            .get_definition("security.authenticator.access_token.firewall1")
            .unwrap()
            .argument(7)
            .unwrap()
            .is_null()
    );
    assert!(
        !container
            .has_definition("security.authenticator.access_token.sender_constraint.dpop.firewall1")
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.access_token.firewall1")
            .unwrap()
            .argument(1)
            .unwrap()),
        "security.access_token_extractor.header"
    );
}

#[test]
fn testDpopBindsTheTokensOfTheFirewallToTheKeyOfTheirProof() {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => "in_memory_token_handler_service_id",
            "dpop" => true,
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    let sender_constraint_id =
        "security.authenticator.access_token.sender_constraint.dpop.firewall1";
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.access_token.firewall1")
            .unwrap()
            .argument(7)
            .unwrap()),
        sender_constraint_id
    );
    let sender_constraint = container.get_definition(sender_constraint_id).unwrap();
    assert_eq!(
        definition(&sender_constraint.argument(0).unwrap())
            .argument(0)
            .unwrap(),
        Value::Array(php_array!["ES256", "RS256"])
    );
    assert_eq!(
        id(&sender_constraint.argument(1).unwrap()),
        "cache.security"
    );
    assert_eq!(sender_constraint.argument(3).unwrap(), Value::from(60));
    assert_eq!(sender_constraint.argument(4).unwrap(), Value::from(5));
    // the same constraint names the scheme of the 403 a missing scope is answered with
    assert_eq!(
        id(&container
            .get_definition("security.fallback_access_denied_handler.firewall1")
            .unwrap()
            .argument(3)
            .unwrap()),
        sender_constraint_id
    );
}

/// A token handler reading nothing of the access token never hands over a "cnf" claim, so a bound
/// token cannot be recognized for one and every request would be refused.
#[rstest]
#[case::the_claims_of_the_user_the_provider_answers(php_array![
    "oidc_user_info" => php_array![
        "base_uri" => "https://www.example.com/userinfo",
        "client" => "oidc.client",
    ],
], "oidc_user_info")]
#[case::the_ticket_a_cas_server_validates(php_array![
    "cas" => php_array!["validation_url" => "https://www.example.com/cas/validate"],
], "cas")]
fn testDpopIsRefusedWithATokenHandlerThatReadsNothingOfTheToken(
    #[case] token_handler: PhpArray,
    #[case] key: &str,
) {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array!["token_handler" => token_handler, "dpop" => true],
        &factory,
    )
    .unwrap();
    assert_fails(
        || {
            create_authenticator(
                &factory,
                &mut container,
                "firewall1",
                &config,
                "userprovider",
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        &format!(
            "The \"dpop\" option of the \"firewall1\" firewall cannot be used with the \"{key}\" token handler"
        ),
    );
}

/// The two handlers that read the claims of the token itself, the "cnf" of a bound one among them.
#[rstest]
#[case::the_signed_token_itself(php_array![
    "oidc" => php_array![
        "algorithms" => php_array!["ES256"],
        "issuers" => php_array!["https://www.example.com"],
        "audience" => "audience",
        "keyset" => "keyset",
        "enforce_at_jwt_type" => true,
    ],
])]
#[case::the_introspection_response(php_array!["oauth2" => true])]
fn testDpopIsAcceptedWithATokenHandlerReadingTheToken(#[case] token_handler: PhpArray) {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array!["token_handler" => token_handler, "dpop" => true],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    assert!(
        container
            .has_definition("security.authenticator.access_token.sender_constraint.dpop.firewall1")
    );
}

#[test]
fn testADpopBoundTokenIsReadFromTheSchemeItIsPresentedUnder() {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => "in_memory_token_handler_service_id",
            "dpop" => true,
            "resource_metadata" => php_array!["resource" => "https://api.example.com"],
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.access_token.firewall1")
            .unwrap()
            .argument(1)
            .unwrap()),
        "security.access_token_extractor.dpop_header"
    );
    // RFC 9728, Section 2: the method is where the token travels, which the scheme does not change
    assert_eq!(
        at(
            &at(
                &container
                    .get_definition(
                        "security.authenticator.access_token.protected_resource_metadata_controller"
                    )
                    .unwrap()
                    .argument(0)
                    .unwrap(),
                "firewall1"
            ),
            "bearer_methods_supported"
        ),
        Value::Array(php_array!["header"])
    );
}

#[test]
fn testTheResourceMetadataOfADpopFirewallAnnouncesThatItRequiresBoundTokens() {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => "in_memory_token_handler_service_id",
            "dpop" => php_array!["algorithms" => php_array!["ES256", "PS256"]],
            "resource_metadata" => php_array!["resource" => "https://api.example.com"],
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    let metadata = at(
        &container
            .get_definition(
                "security.authenticator.access_token.protected_resource_metadata_controller",
            )
            .unwrap()
            .argument(0)
            .unwrap(),
        "firewall1",
    );
    assert_eq!(
        at(&metadata, "dpop_signing_alg_values_supported"),
        Value::Array(php_array!["ES256", "PS256"])
    );
    assert_eq!(
        at(&metadata, "dpop_bound_access_tokens_required"),
        Value::Bool(true)
    );
}

#[test]
fn testTheResourceMetadataOfABearerFirewallSaysNothingOfDpop() {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => "in_memory_token_handler_service_id",
            "resource_metadata" => php_array!["resource" => "https://api.example.com"],
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    let metadata = at(
        &container
            .get_definition(
                "security.authenticator.access_token.protected_resource_metadata_controller",
            )
            .unwrap()
            .argument(0)
            .unwrap(),
        "firewall1",
    );
    assert!(!has(&metadata, "dpop_signing_alg_values_supported"));
    assert!(!has(&metadata, "dpop_bound_access_tokens_required"));
}

#[test]
fn testNoResourceMetadataIsServedByDefault() {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array!["token_handler" => "in_memory_token_handler_service_id"],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    assert!(
        container
            .get_definition("security.authenticator.access_token.firewall1")
            .unwrap()
            .argument(6)
            .unwrap()
            .is_null()
    );
    assert_eq!(
        container
            .get_parameter("security.access_token.resource_metadata_paths")
            .unwrap(),
        Value::Array(PhpArray::new())
    );
    assert_eq!(
        container
            .get_definition(
                "security.authenticator.access_token.protected_resource_metadata_controller"
            )
            .unwrap()
            .argument(0)
            .unwrap(),
        Value::Array(PhpArray::new())
    );
}

#[test]
fn testResourceMetadataIsServedAtTheWellKnownPath() {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => "in_memory_token_handler_service_id",
            "resource_metadata" => php_array![
                "authorization_servers" => "https://accounts.example.com",
                "scopes_supported" => php_array!["profile", "email"],
                "resource_name" => "My API",
            ],
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    // without a "resource", the URL can only be resolved against the incoming request
    assert_eq!(
        container
            .get_definition("security.authenticator.access_token.firewall1")
            .unwrap()
            .argument(6)
            .unwrap(),
        Value::from("/.well-known/oauth-protected-resource")
    );
    assert_eq!(
        container
            .get_parameter("security.access_token.resource_metadata_paths")
            .unwrap(),
        Value::Array(php_array!["firewall1" => "/.well-known/oauth-protected-resource"])
    );
    assert_eq!(
        container
            .get_definition(
                "security.authenticator.access_token.protected_resource_metadata_controller"
            )
            .unwrap()
            .argument(0)
            .unwrap(),
        Value::Array(php_array![
            "firewall1" => php_array![
                "authorization_servers" => php_array!["https://accounts.example.com"],
                "scopes_supported" => php_array!["profile", "email"],
                "bearer_methods_supported" => php_array!["header"],
                "resource_name" => "My API",
            ],
        ])
    );
}

#[test]
fn testTheResourcePathIsInsertedAfterTheWellKnownPath() {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => "in_memory_token_handler_service_id",
            "resource_metadata" => php_array!["resource" => "https://api.example.com:8443/v1/"],
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.access_token.firewall1")
            .unwrap()
            .argument(6)
            .unwrap(),
        Value::from("https://api.example.com:8443/.well-known/oauth-protected-resource/v1")
    );
    assert_eq!(
        container
            .get_parameter("security.access_token.resource_metadata_paths")
            .unwrap(),
        Value::Array(php_array!["firewall1" => "/.well-known/oauth-protected-resource/v1"])
    );
    assert_eq!(
        container
            .get_definition(
                "security.authenticator.access_token.protected_resource_metadata_controller"
            )
            .unwrap()
            .argument(0)
            .unwrap(),
        Value::Array(php_array![
            "firewall1" => php_array![
                "resource" => "https://api.example.com:8443/v1/",
                "bearer_methods_supported" => php_array!["header"],
            ],
        ])
    );
}

#[rstest]
#[case::aliases(php_array!["header", "request_body", "query_string"], php_array!["header", "body", "query"])]
#[case::service_ids(php_array!["security.access_token_extractor.query_string"], php_array!["query"])]
#[case::the_same_method_twice(php_array!["header", "security.access_token_extractor.header"], php_array!["header"])]
#[case::a_custom_extractor_names_no_method(php_array!["custom_extractor_service_id"], PhpArray::new())]
#[case::a_custom_extractor_next_to_a_known_one(php_array!["custom_extractor_service_id", "header"], php_array!["header"])]
fn testBearerMethodsAreDeducedFromTheTokenExtractors(
    #[case] extractors: PhpArray,
    #[case] expected: PhpArray,
) {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => "in_memory_token_handler_service_id",
            "token_extractors" => extractors,
            "resource_metadata" => PhpArray::new(),
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    let metadata = at(
        &container
            .get_definition(
                "security.authenticator.access_token.protected_resource_metadata_controller",
            )
            .unwrap()
            .argument(0)
            .unwrap(),
        "firewall1",
    );
    assert_eq!(
        maybe(&metadata, "bearer_methods_supported")
            .unwrap_or_else(|| Value::Array(PhpArray::new())),
        Value::Array(expected)
    );
}

#[test]
fn testConfiguredBearerMethodsWinOverTheDeducedOnes() {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => "in_memory_token_handler_service_id",
            "token_extractors" => php_array!["custom_extractor_service_id"],
            "resource_metadata" => php_array!["bearer_methods_supported" => "header"],
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    let metadata = at(
        &container
            .get_definition(
                "security.authenticator.access_token.protected_resource_metadata_controller",
            )
            .unwrap()
            .argument(0)
            .unwrap(),
        "firewall1",
    );
    assert_eq!(
        at(&metadata, "bearer_methods_supported"),
        Value::Array(php_array!["header"])
    );
}

#[rstest]
#[case::oidc(php_array![
    "oidc" => php_array![
        "enforce_at_jwt_type" => false,
        "keyset" => "keyset",
        "audience" => "audience",
        "issuers" => php_array!["https://accounts.example.com", "https://login.example.com"],
    ],
], Value::Array(php_array!["https://accounts.example.com", "https://login.example.com"]))]
#[case::oidc_with_discovery(php_array![
    "oidc" => php_array![
        "enforce_at_jwt_type" => false,
        "discovery" => php_array!["base_uri" => "https://accounts.example.com/"],
        "audience" => "audience",
        "issuers" => php_array!["https://accounts.example.com"],
    ],
], Value::Array(php_array!["https://accounts.example.com"]))]
#[case::oidc_with_discovery_and_no_issuers(php_array![
    "oidc" => php_array![
        "enforce_at_jwt_type" => false,
        "discovery" => php_array!["base_uri" => "https://accounts.example.com/"],
        "audience" => "audience",
    ],
], Value::Null)]
#[case::oauth2(php_array!["oauth2" => php_array!["issuer" => "https://accounts.example.com"]], Value::Array(php_array!["https://accounts.example.com"]))]
#[case::oauth2_without_issuer(php_array!["oauth2" => true], Value::Null)]
#[case::a_service(php_array!["id" => "in_memory_token_handler_service_id"], Value::Null)]
fn testAuthorizationServersDefaultToTheIssuersOfTheTokenHandler(
    #[case] token_handler: PhpArray,
    #[case] expected: Value,
) {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => token_handler,
            "resource_metadata" => PhpArray::new(),
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    let metadata = at(
        &container
            .get_definition(
                "security.authenticator.access_token.protected_resource_metadata_controller",
            )
            .unwrap()
            .argument(0)
            .unwrap(),
        "firewall1",
    );
    assert_eq!(
        maybe(&metadata, "authorization_servers").unwrap_or(Value::Null),
        expected
    );
}

#[test]
fn testConfiguredAuthorizationServersWinOverTheIssuersOfTheTokenHandler() {
    let mut container = container();
    let factory = factory();
    let config = process(php_array![
    "token_handler" => php_array!["oauth2" => php_array!["issuer" => "https://accounts.example.com"]],
    "resource_metadata" => php_array!["authorization_servers" => "https://login.example.com"],
], &factory).unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    let metadata = at(
        &container
            .get_definition(
                "security.authenticator.access_token.protected_resource_metadata_controller",
            )
            .unwrap()
            .argument(0)
            .unwrap(),
        "firewall1",
    );
    assert_eq!(
        at(&metadata, "authorization_servers"),
        Value::Array(php_array!["https://login.example.com"])
    );
}

#[rstest]
#[case::oidc(php_array![
    "oidc" => php_array![
        "enforce_at_jwt_type" => true,
        "keyset" => "keyset",
        "issuers" => php_array!["https://accounts.example.com"],
    ],
])]
#[case::oauth2(php_array!["oauth2" => true])]
#[case::oauth2_with_signed_response(php_array![
    "oauth2" => php_array![
        "issuer" => "https://accounts.example.com",
        "response_signature" => php_array!["enabled" => true, "keyset" => "{\"keys\":[]}"],
    ],
])]
fn testAudienceDefaultsToTheResourceOfResourceMetadata(#[case] token_handler: PhpArray) {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => token_handler,
            "resource_metadata" => php_array!["resource" => "https://api.example.com/v1"],
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .argument(2)
            .unwrap(),
        Value::from("https://api.example.com/v1")
    );
}

#[rstest]
#[case::oidc(php_array![
    "oidc" => php_array![
        "enforce_at_jwt_type" => true,
        "keyset" => "keyset",
        "issuers" => php_array!["https://accounts.example.com"],
        "audience" => "showcase-api",
    ],
])]
#[case::oauth2(php_array!["oauth2" => php_array!["audience" => "showcase-api"]])]
fn testConfiguredAudienceWinsOverTheResourceOfResourceMetadata(#[case] token_handler: PhpArray) {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => token_handler,
            "resource_metadata" => php_array!["resource" => "https://api.example.com/v1"],
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .argument(2)
            .unwrap(),
        Value::from("showcase-api")
    );
}

#[rstest]
#[case::no_resource_metadata(PhpArray::new())]
#[case::resource_metadata_without_a_resource(php_array!["resource_metadata" => PhpArray::new()])]
#[case::resource_metadata_with_a_path(php_array!["resource_metadata" => php_array!["resource" => "/v1"]])]
fn testOidcAudienceIsRequiredWhenResourceMetadataHasNoResourceUrl(#[case] extra_config: PhpArray) {
    assert_fails(
        || {
            process(
                union(
                    php_array![
                        "token_handler" => php_array![
                            "oidc" => php_array![
                                "enforce_at_jwt_type" => true,
                                "keyset" => "keyset",
                                "issuers" => php_array!["https://accounts.example.com"],
                            ],
                        ],
                    ],
                    &extra_config,
                ),
                &factory(),
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "You must set the \"audience\" of the \"oidc\" token handler when ",
            "the \"resource\" of \"resource_metadata\" is not a URL."
        ),
    );
}

#[rstest]
#[case::no_resource_metadata(PhpArray::new())]
#[case::resource_metadata_without_a_resource(php_array!["resource_metadata" => PhpArray::new()])]
#[case::resource_metadata_with_a_path(php_array!["resource_metadata" => php_array!["resource" => "/v1"]])]
fn testOAuth2SignedResponseRequiresAudienceWhenResourceMetadataHasNoResourceUrl(
    #[case] extra_config: PhpArray,
) {
    assert_fails(
        || {
            process(
                union(
                    php_array![
                        "token_handler" => php_array![
                            "oauth2" => php_array![
                                "issuer" => "https://accounts.example.com",
                                "response_signature" => php_array!["enabled" => true, "keyset" => "{\"keys\":[]}"],
                            ],
                        ],
                    ],
                    &extra_config,
                ),
                &factory(),
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The \"issuer\" and \"audience\" options of the \"oauth2\" token ",
            "handler are required when \"response_signature\" is enabled: ",
            "RFC 9701 §5 makes \"iss\" and \"aud\" mandatory claims of the ",
            "response."
        ),
    );
}

#[test]
fn testEachFirewallGetsItsOwnMetadata() {
    let mut container = container();
    let factory = factory();
    for (firewall_name, resource) in [
        ("firewall1", "https://example.com/api"),
        ("firewall2", "https://example.com/admin"),
    ] {
        let config = process(
            php_array![
                "token_handler" => "in_memory_token_handler_service_id",
                "resource_metadata" => php_array!["resource" => resource],
            ],
            &factory,
        )
        .unwrap();
        create_authenticator(
            &factory,
            &mut container,
            firewall_name,
            &config,
            "userprovider",
        )
        .unwrap();
    }
    assert_eq!(
        container
            .get_parameter("security.access_token.resource_metadata_paths")
            .unwrap(),
        Value::Array(php_array![
            "firewall1" => "/.well-known/oauth-protected-resource/api",
            "firewall2" => "/.well-known/oauth-protected-resource/admin",
        ])
    );
    let metadata = container
        .get_definition(
            "security.authenticator.access_token.protected_resource_metadata_controller",
        )
        .unwrap()
        .argument(0)
        .unwrap();
    assert_eq!(
        metadata
            .as_array()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        [Key::from("firewall1"), Key::from("firewall2")]
    );
}

#[rstest]
#[case::a_host_without_a_scheme("api.example.com/v1")]
#[case::not_https("http://api.example.com")]
#[case::a_test_domain_over_http("http://api.example.test")]
#[case::with_a_fragment("https://api.example.com/v1#api")]
#[case::no_url_at_all("https://api.example.com:port/v1")]
#[case::a_path_with_a_fragment("/v1#api")]
#[case::a_network_path_reference("//api.example.com/v1")]
fn testInvalidResourceIdentifier(#[case] resource: &str) {
    assert_fails(
        || {
            process(
                php_array![
                    "token_handler" => "in_memory_token_handler_service_id",
                    "resource_metadata" => php_array!["resource" => resource],
                ],
                &factory(),
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The protected resource \"resource\" identifier must be an ",
            "HTTPS URL without a fragment"
        ),
    );
}

#[rstest]
#[case::https(
    "https://api.example.com",
    "/.well-known/oauth-protected-resource",
    "https://api.example.com/.well-known/oauth-protected-resource"
)]
#[case::a_loopback_host_over_http(
    "http://127.0.0.1:8000/api",
    "/.well-known/oauth-protected-resource/api",
    "http://127.0.0.1:8000/.well-known/oauth-protected-resource/api"
)]
#[case::a_localhost_subdomain_over_http(
    "http://api.localhost",
    "/.well-known/oauth-protected-resource",
    "http://api.localhost/.well-known/oauth-protected-resource"
)]
#[case::with_a_query(
    "https://api.example.com/v1?tenant=acme",
    "/.well-known/oauth-protected-resource/v1",
    "https://api.example.com/.well-known/oauth-protected-resource/v1?tenant=acme"
)]
#[case::a_path(
    "/v1/",
    "/.well-known/oauth-protected-resource/v1",
    "/.well-known/oauth-protected-resource/v1"
)]
#[case::a_path_with_a_query(
    "/v1?tenant=acme",
    "/.well-known/oauth-protected-resource/v1",
    "/.well-known/oauth-protected-resource/v1?tenant=acme"
)]
fn testValidResourceIdentifier(
    #[case] resource: &str,
    #[case] expected_path: &str,
    #[case] expected_uri: &str,
) {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array![
            "token_handler" => "in_memory_token_handler_service_id",
            "resource_metadata" => php_array!["resource" => resource],
        ],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        at(
            &container
                .get_parameter("security.access_token.resource_metadata_paths")
                .unwrap(),
            "firewall1"
        ),
        Value::from(expected_path)
    );
    assert_eq!(
        container
            .get_definition("security.authenticator.access_token.firewall1")
            .unwrap()
            .argument(6)
            .unwrap(),
        Value::from(expected_uri)
    );
}

#[rstest]
#[case::oidc(php_array![
    "oidc" => php_array![
        "issuers" => php_array!["https://www.example.com"],
        "audience" => "audience",
        "keyset" => "keyset",
        "enforce_at_jwt_type" => true,
    ],
])]
#[case::oidc_with_discovery(php_array![
    "oidc" => php_array![
        "issuers" => php_array!["https://www.example.com"],
        "audience" => "audience",
        "discovery" => php_array!["base_uri" => "https://www.example.com/realms/demo/"],
        "enforce_at_jwt_type" => true,
    ],
])]
#[case::oidc_user_info(php_array![
    "oidc_user_info" => php_array![
        "base_uri" => "https://www.example.com/userinfo",
        "client" => "oidc.client",
    ],
])]
#[case::oauth2(php_array!["oauth2" => true])]
#[case::cas(php_array![
    "cas" => php_array!["validation_url" => "https://www.example.com/cas/validate"],
])]
fn testBuiltInTokenHandlersAreLazy(#[case] token_handler: PhpArray) {
    let mut container = container();
    let factory = factory();
    let config = process(php_array!["token_handler" => token_handler], &factory).unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    assert!(
        container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .is_lazy()
    );
}

#[test]
fn testATokenHandlerServiceIsLeftAsDefined() {
    let mut container = container();
    let factory = factory();
    let config = process(
        php_array!["token_handler" => "in_memory_token_handler_service_id"],
        &factory,
    )
    .unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &config,
        "userprovider",
    )
    .unwrap();
    assert!(
        !container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .is_lazy()
    );
}

#[test]
fn testNotSettingTheAtJwtTypeEnforcementIsDeprecated() {
    let mut container = container();
    let config = php_array![
        "token_handler" => php_array![
            "oidc" => php_array![
                "algorithms" => php_array!["RS256", "ES256"],
                "issuers" => php_array!["https://www.example.com"],
                "audience" => "audience",
                "keyset" => "{\"keys\":[{\"kty\":\"EC\",\"crv\":\"P-256\",\"x\":\"FtgMtrsKDboRO-Zo0XC7tDJTATHVmwuf9GK409kkars\",\"y\":\"rWDE0ERU2SfwGYCo1DWWdgFEbZ0MiAXLRBBOzBgs_jY\",\"d\":\"4G7bRIiKih0qrFxc0dtvkHUll19tTyctoCR3eIbOrO0\"}]}",
            ],
        ],
    ];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    let ((), seen) = symfony_deprecation_contracts::collect(|| {
        create_authenticator(
            &factory,
            &mut container,
            "firewall1",
            &finalized_config,
            "userprovider",
        )
        .unwrap();
    });
    assert_eq!(
        seen.iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect::<Vec<_>>(),
        [
            "Since symfony/security-bundle 8.2: Not setting the \"enforce_at_jwt_type\" option of the \"oidc\" token handler is deprecated, set it explicitly; it will default to true in 9.0."
        ]
    );
    assert_eq!(
        container
            .get_definition("security.access_token_handler.firewall1")
            .unwrap()
            .argument(8)
            .unwrap(),
        Value::Bool(false)
    );
}

#[test]
fn testOidcTokenHandlerConfigurationWithEnforcedAtJwtType() {
    let mut container = container();
    let jwkset = "{\"keys\":[{\"kty\":\"EC\",\"crv\":\"P-256\",\"x\":\"FtgMtrsKDboRO-Zo0XC7tDJTATHVmwuf9GK409kkars\",\"y\":\"rWDE0ERU2SfwGYCo1DWWdgFEbZ0MiAXLRBBOzBgs_jY\",\"d\":\"4G7bRIiKih0qrFxc0dtvkHUll19tTyctoCR3eIbOrO0\"}]}";
    let config = php_array![
        "token_handler" => php_array![
            "oidc" => php_array![
                "algorithms" => php_array!["RS256", "ES256"],
                "issuers" => php_array!["https://www.example.com"],
                "audience" => "audience",
                "keyset" => jwkset,
                "enforce_at_jwt_type" => true,
            ],
        ],
    ];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    let expected = php_array![
        "index_0" => Value::from(Definition::child("security.access_token_handler.oidc.signature").replace_argument(0, php_array!["RS256", "ES256"]).unwrap()),
        "index_1" => Value::from(Definition::child("security.access_token_handler.oidc.jwkset").replace_argument(0, jwkset).unwrap()),
        "index_2" => "audience",
        "index_3" => php_array!["https://www.example.com"],
        "index_4" => "sub",
        "index_7" => 0,
        "index_8" => true,
    ];
    assert_arguments(&container, expected);
}

#[test]
fn testOidcTokenHandlerConfigurationWithAllowedTimeDrift() {
    let mut container = container();
    let jwkset = "{\"keys\":[{\"kty\":\"EC\",\"crv\":\"P-256\",\"x\":\"FtgMtrsKDboRO-Zo0XC7tDJTATHVmwuf9GK409kkars\",\"y\":\"rWDE0ERU2SfwGYCo1DWWdgFEbZ0MiAXLRBBOzBgs_jY\",\"d\":\"4G7bRIiKih0qrFxc0dtvkHUll19tTyctoCR3eIbOrO0\"},{\"kty\":\"EC\",\"crv\":\"P-256\",\"x\":\"0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4\",\"y\":\"KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo\",\"d\":\"iA_TV2zvftni_9aFAQwFO_9aypfJFCSpcCyevDvz220\"}]}";
    let config = php_array![
        "token_handler" => php_array![
            "oidc" => php_array![
                "enforce_at_jwt_type" => false,
                "algorithms" => php_array!["RS256", "ES256"],
                "issuers" => php_array!["https://www.example.com"],
                "audience" => "audience",
                "keyset" => jwkset,
                "allowed_time_drift" => 5,
            ],
        ],
    ];
    let factory = factory();
    let finalized_config = process(config, &factory).unwrap();
    create_authenticator(
        &factory,
        &mut container,
        "firewall1",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    let expected = php_array![
        "index_0" => Value::from(Definition::child("security.access_token_handler.oidc.signature").replace_argument(0, php_array!["RS256", "ES256"]).unwrap()),
        "index_1" => Value::from(Definition::child("security.access_token_handler.oidc.jwkset").replace_argument(0, jwkset).unwrap()),
        "index_2" => "audience",
        "index_3" => php_array!["https://www.example.com"],
        "index_4" => "sub",
        "index_7" => 5,
        "index_8" => false,
    ];
    assert_arguments(&container, expected);
}
