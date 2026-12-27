//! Port of `Tests/DependencyInjection/Security/Factory/AccessTokenFactoryTest.php`.
//!
//! PHP's `class_exists()` sees the packages installed with the bundle's
//! tests (web-token/jwt-library, symfony/http-client, symfony/cache,
//! symfony/console): the containers here have those classes in their
//! class registry, where the factories look them up.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Security/Factory/AccessTokenFactoryTest.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{ClassMetadata, ClassRegistry, ContainerBuilder, Definition};
use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory};
use symfony_security_bundle::dependency_injection::security::access_token::oidc_token_handler_factory::{
    HTTP_CLIENT_INTERFACE, JOSE_ALGORITHM, OIDC_TOKEN_GENERATE_COMMAND,
};
use symfony_security_bundle::dependency_injection::security::access_token::oidc_user_info_token_handler_factory::CACHE_INTERFACE;
use symfony_security_bundle::dependency_injection::security::access_token::{
    CasTokenHandlerFactory, OAuth2TokenHandlerFactory, OidcTokenHandlerFactory,
    OidcUserInfoTokenHandlerFactory, ServiceTokenHandlerFactory,
};
use symfony_security_bundle::dependency_injection::security::factory::{
    AccessTokenFactory, AuthenticatorFactoryInterface,
};
use symfony_security_http::access_token::oidc::oidc_token_handler::DiscoveryCache;
use symfony_security_http::access_token::oidc::{OidcTokenHandler, OidcTokenHandlerOptions};
use symfony_security_http::access_token::oidc::jose::AlgorithmManager;

const JWKSET: &str = r#"{"keys":[{"kty":"EC","crv":"P-256","x":"FtgMtrsKDboRO-Zo0XC7tDJTATHVmwuf9GK409kkars","y":"rWDE0ERU2SfwGYCo1DWWdgFEbZ0MiAXLRBBOzBgs_jY","d":"4G7bRIiKih0qrFxc0dtvkHUll19tTyctoCR3eIbOrO0"},{"kty":"EC","crv":"P-256","x":"0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4","y":"KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo","d":"iA_TV2zvftni_9aFAQwFO_9aypfJFCSpcCyevDvz220"}]}"#;

const USER_INFO_URI: &str = "https://www.example.com/realms/demo/protocol/openid-connect/userinfo";

/// `new ContainerBuilder()`, with the classes of the test's packages.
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
fn testInvalidOidcTokenHandlerConfigurationMissingAlgorithmParameters() {
    assert_invalid(
        php_array![
            "token_handler" => php_array!["oidc" => php_array![
                "issuers" => php_array!["https://www.example.com"],
                "audience" => "audience",
                "keyset" => "keyset",
            ]],
        ],
        "The child config \"algorithms\" under \"access_token.token_handler.oidc\" must be configured: Algorithms used to sign the token.",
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
