//! Port of `Tests/DependencyInjection/Security/Factory/OidcLoginFactoryTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Security/Factory/OidcLoginFactoryTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::dependency_injection::security::factory::{
    AuthenticatorFactoryInterface as _, OidcLoginFactory,
};
use rstest::rstest;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::argument::ServiceLocatorArgument;
use symfony_dependency_injection::reference::Reference;
use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::mock_http_client::{MockHttpClient, ResponseFactory};

use crate::definitions::{
    Failure, INVALID_CONFIGURATION_EXCEPTION, assert_fails, at, create, definition, id, item, norm,
    union,
};

const SIGNING_KEY: &str = "{\"kty\":\"EC\",\"crv\":\"P-256\",\"x\":\"0QEAsI1wGI-dmYatdUZoWSRWggLEpyzopuhwk-YUnA4\",\"y\":\"KYl-qyZ26HobuYwlQh-r0iHX61thfP82qqEku7i0woo\",\"d\":\"iA_TV2zvftni_9aFAQwFO_9aypfJFCSpcCyevDvz220\"}";

/// `new ContainerBuilder()`, with the classes PHP's `class_exists()` finds.
fn container() -> ContainerBuilder {
    crate::passes_recorded::container()
}

/// `processConfig($config, $factory)`.
fn process_config(config: PhpArray, factory: &OidcLoginFactory) -> Result<PhpArray, Failure> {
    crate::definitions::process(factory, "oidc-login", config)
}

const NO_CLIENT_AUTHENTICATION: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\NoClientAuthentication";

#[test]
fn testBasicServiceConfiguration() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "check_path" => "/oidc/callback",
    ];
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(config, &factory).unwrap();
    create(
        &factory,
        &mut container,
        "main",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert!(container.has_definition("security.authenticator.oidc_login"));
    assert!(container.has_definition("security.authenticator.oidc_login.main"));
    assert!(container.has_definition("security.authenticator.oidc_login.discovery.main"));
    assert!(container.has_definition("security.authenticator.oidc_login.client.main"));
    // the discovery service and the client id are injected directly, not fetched through the OIDC client
    let authenticator = container
        .get_definition("security.authenticator.oidc_login.main")
        .unwrap();
    assert_eq!(
        id(&authenticator.argument(3).unwrap()),
        "security.authenticator.oidc_login.discovery.main"
    );
    assert_eq!(
        authenticator.argument(5).unwrap(),
        Value::from("my-client-id")
    );
    // the authorization request event goes through the firewall dispatcher, as every other authentication event
    assert_eq!(
        id(&authenticator.argument(12).unwrap()),
        "security.event_dispatcher.main"
    );
    // the endpoints checked against the transport of the discovery document stay wired
    // on the per-firewall child definition, which computes them from the claims source
    let discovery_main = container
        .get_definition("security.authenticator.oidc_login.discovery.main")
        .unwrap();
    assert_eq!(
        discovery_main.argument(6).unwrap(),
        Value::Array(php_array![
            "authorization_endpoint",
            "token_endpoint",
            "userinfo_endpoint"
        ])
    );
    // the per-firewall discovery definition carries the kernel.reset tag with method reset
    assert_eq!(
        discovery_main.tags(),
        php_array!["kernel.reset" => php_array![php_array!["method" => "reset"]]]
    );
}

#[test]
fn testTheDiscoveryUrlIsLeftRelativeToTheIssuerByDefault() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "check_path" => "/oidc/callback",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let discovery = container
        .get_definition("security.authenticator.oidc_login.discovery.main")
        .unwrap();
    assert!(!discovery.arguments().contains_key(&Key::from("index_2")));
    assert_eq!(
        discovery.argument(3).unwrap(),
        Value::from("https://provider.example.com")
    );
}

#[test]
fn testDiscoveryUriNamesTheDocumentUrlAndLeavesTheIssuerAlone() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "discovery_uri" => "https://provider.internal/.well-known/openid-configuration",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "check_path" => "/oidc/callback",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let discovery = container
        .get_definition("security.authenticator.oidc_login.discovery.main")
        .unwrap();
    assert_eq!(
        discovery.argument(2).unwrap(),
        Value::from("https://provider.internal/.well-known/openid-configuration")
    );
    assert_eq!(
        discovery.argument(3).unwrap(),
        Value::from("https://provider.example.com")
    );
}

#[test]
fn testTheServicesThatReachTheProviderAreLazy() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    assert!(
        container
            .get_definition("security.authenticator.oidc_login.discovery.main")
            .unwrap()
            .is_lazy()
    );
    assert!(
        container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .is_lazy()
    );
    assert!(
        container
            .get_definition("security.authenticator.oidc_login.signature_verifier.main")
            .unwrap()
            .is_lazy()
    );
}

#[test]
fn testFirewallUserProviderIsInjected() {
    // the user provider loads the user, so that the token stored in the session can be
    // refreshed by the very same provider on the next request
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "security.user.provider.concrete.oidc",
    )
    .unwrap();
    let authenticator = container
        .get_definition("security.authenticator.oidc_login.main")
        .unwrap();
    assert_eq!(
        id(&authenticator.argument(1).unwrap()),
        "security.user.provider.concrete.oidc"
    );
}

#[test]
fn testScopeDefaultsToOpenid() {
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    assert_eq!(
        item(&finalized_config, "scope"),
        Value::Array(php_array!["openid"])
    );
}

#[test]
fn testScopeIsInjectedIntoTheAuthenticatorOptions() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "scope" => "openid profile email",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let options = container
        .get_definition("security.authenticator.oidc_login.main")
        .unwrap()
        .argument(8)
        .unwrap();
    assert_eq!(
        at(&options, "scope"),
        Value::Array(php_array!["openid profile email"])
    );
}

#[test]
fn testEndSessionListenerRegistration() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "check_path" => "/oidc/callback",
        "enable_end_session" => true,
        "post_logout_redirect_path" => "/logged-out",
    ];
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(config, &factory).unwrap();
    create(
        &factory,
        &mut container,
        "main",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert!(
        container.has_definition("security.authenticator.oidc_login.end_session_listener.main")
    );
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.end_session_listener.main")
            .unwrap()
            .argument(4)
            .unwrap(),
        Value::from("main")
    );
}

#[test]
fn testEndSessionListenerNotRegisteredByDefault() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "check_path" => "/oidc/callback",
    ];
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(config, &factory).unwrap();
    create(
        &factory,
        &mut container,
        "main",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert!(
        !container.has_definition("security.authenticator.oidc_login.end_session_listener.main")
    );
}

#[test]
fn testGetKey() {
    let factory = OidcLoginFactory::new();
    assert_eq!(factory.get_key(), "oidc-login");
}

#[test]
fn testGetPriority() {
    let factory = OidcLoginFactory::new();
    assert_eq!(factory.get_priority(), -25);
}

#[test]
fn testDefaultConfiguration() {
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "check_path" => "/oidc/callback",
    ];
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(config, &factory).unwrap();
    assert_eq!(
        item(&finalized_config, "check_path"),
        Value::from("/oidc/callback")
    );
    assert_eq!(
        item(&finalized_config, "scope"),
        Value::Array(php_array!["openid"])
    );
    assert_eq!(
        at(&item(&finalized_config, "pkce"), "enabled"),
        Value::Bool(true)
    );
    assert_eq!(
        at(&item(&finalized_config, "pkce"), "method"),
        Value::from("S256")
    );
    assert_eq!(
        item(&finalized_config, "discovery_cache_ttl"),
        Value::from(3600)
    );
    assert_eq!(
        item(&finalized_config, "authorization_params"),
        Value::Array(PhpArray::new())
    );
    assert_eq!(
        at(&item(&finalized_config, "refresh_access_token"), "enabled"),
        Value::Bool(false)
    );
    assert_eq!(
        at(&item(&finalized_config, "refresh_access_token"), "leeway"),
        Value::from(30)
    );
    assert!(!finalized_config.contains_key(&Key::from("max_age")));
}

#[test]
fn testMaxAgeAndAuthorizationParamsArePassedToTheAuthenticator() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "check_path" => "/oidc/callback",
        "max_age" => 3600,
        "authorization_params" => php_array!["prompt" => "consent", "ui_locales" => "fr"],
    ];
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(config, &factory).unwrap();
    create(
        &factory,
        &mut container,
        "main",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    let authenticator = container
        .get_definition("security.authenticator.oidc_login.main")
        .unwrap();
    assert_eq!(
        at(&authenticator.argument(8).unwrap(), "max_age"),
        Value::from(3600)
    );
    assert_eq!(
        authenticator.argument(9).unwrap(),
        Value::Array(php_array!["prompt" => "consent", "ui_locales" => "fr"])
    );
}

#[test]
fn testAuthorizationParamNamesWithDashesAreNotNormalized() {
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "check_path" => "/oidc/callback",
        "authorization_params" => php_array!["x-tenant" => "acme"],
    ];
    let finalized_config = process_config(config, &OidcLoginFactory::new()).unwrap();
    assert_eq!(
        item(&finalized_config, "authorization_params"),
        Value::Array(php_array!["x-tenant" => "acme"])
    );
}

#[test]
fn testAuthorizationParamsCannotSetTheManagedParameters() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => "app.client_authentication",
                    "authorization_params" => php_array!["code_challenge" => ""],
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "The OIDC \"authorization_params\" option cannot set",
    );
}

#[test]
fn testAuthorizationParamsCannotNameTheDpopKey() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => "app.client_authentication",
                    "authorization_params" => php_array!["dpop_jkt" => "another-key-thumbprint"],
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "nor \"dpop_jkt\": the authenticator manages these",
    );
}

#[test]
fn testPkceMethodRejectsUnknownValue() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => "app.client_authentication",
                    "pkce" => php_array!["method" => "S512"],
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "",
    );
}

#[test]
fn testRequiredOptions() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "client_id" => "my-client-id",
                    "client_authentication" => "app.client_authentication",
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "",
    );
}

#[test]
fn testCheckPathDefaultsToCallback() {
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    assert_eq!(
        item(&finalized_config, "check_path"),
        Value::from("/oidc/callback")
    );
}

#[test]
fn testDiscoveryCacheTtlDefaultsToAnHour() {
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    assert_eq!(
        item(&finalized_config, "discovery_cache_ttl"),
        Value::from(3600)
    );
}

#[test]
fn testAllowedTimeDriftDefaultsToZero() {
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    assert_eq!(
        item(&finalized_config, "allowed_time_drift"),
        Value::from(0)
    );
}

#[test]
fn testProviderUriIsInjectedAsTheDiscoveryIssuer() {
    // the value is passed as it is configured: an environment variable is still a
    // placeholder here, so OidcDiscovery is what trims it and builds the discovery URL
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com/",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let discovery = container
        .get_definition("security.authenticator.oidc_login.discovery.main")
        .unwrap();
    assert_eq!(
        discovery.argument(3).unwrap(),
        Value::from("https://provider.example.com/")
    );
    // the configuration URL is left to the parent definition, relative to the issuer
    assert!(!discovery.arguments().contains_key(&Key::from("index_2")));
}

#[test]
fn testDiscoveryCacheTtlIsInjectedIntoTheDiscoveryService() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "discovery_cache_ttl" => 60,
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.discovery.main")
            .unwrap()
            .argument(4)
            .unwrap(),
        Value::from(60)
    );
}

#[test]
fn testAllowedTimeDriftIsInjectedIntoTheIdTokenService() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "allowed_time_drift" => 60,
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let id_token = container
        .get_definition("security.authenticator.oidc_login.id_token.main")
        .unwrap();
    assert_eq!(id_token.argument(1).unwrap(), Value::from(60));
    let authenticator = container
        .get_definition("security.authenticator.oidc_login.main")
        .unwrap();
    assert_eq!(
        id(&authenticator.argument(4).unwrap()),
        "security.authenticator.oidc_login.id_token.main"
    );
}

#[rstest]
#[case::discovery_cache_ttl("discovery_cache_ttl")]
#[case::allowed_time_drift("allowed_time_drift")]
fn testRejectsNegativeTtls(#[case] option: &str) {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => "app.client_authentication",
                    option => -1,
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "",
    );
}

#[test]
fn testCallbackRouteIsRegistered() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "check_path" => "/oidc/callback",
    ];
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(config, &factory).unwrap();
    create(
        &factory,
        &mut container,
        "main",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_parameter("security.oidc_login.callback_uris")
            .unwrap(),
        Value::Array(php_array!["main" => "/oidc/callback"])
    );
}

#[test]
fn testCallbackRouteNameIsNotRegistered() {
    // check_path may be a route name, in which case no route is declared for it
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "check_path" => "oidc_callback_route",
    ];
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(config, &factory).unwrap();
    create(
        &factory,
        &mut container,
        "main",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        item(&finalized_config, "check_path"),
        Value::from("oidc_callback_route")
    );
    // no route is declared for a route name, but the parameter the route loader
    // is wired on must exist
    assert_eq!(
        container
            .get_parameter("security.oidc_login.callback_uris")
            .unwrap(),
        Value::Array(PhpArray::new())
    );
}

#[test]
fn testStartRouteIsRegistered() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
    ];
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(config, &factory).unwrap();
    create(
        &factory,
        &mut container,
        "main",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_parameter("security.oidc_login.start_paths")
            .unwrap(),
        Value::Array(php_array!["main" => "/oidc/start"])
    );
    let locator = container
        .get_definition("security.authenticator.oidc_login.start_controller")
        .unwrap()
        .argument(0)
        .unwrap();
    assert_eq!(
        norm(&Value::Array(
            ServiceLocatorArgument::from_value(&locator)
                .unwrap()
                .values()
        )),
        norm(&Value::Array(php_array![
            "main" => Value::from(Reference::new("security.authenticator.oidc_login.main")),
        ]))
    );
}

#[test]
fn testStartRouteNameIsNotRegistered() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
        "start_path" => "oidc_start_route",
    ];
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(config, &factory).unwrap();
    create(
        &factory,
        &mut container,
        "main",
        &finalized_config,
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_parameter("security.oidc_login.start_paths")
            .unwrap(),
        Value::Array(PhpArray::new())
    );
    // the controller still serves the firewall, as the named route may point to it
    let locator = container
        .get_definition("security.authenticator.oidc_login.start_controller")
        .unwrap()
        .argument(0)
        .unwrap();
    assert_eq!(
        norm(&Value::Array(
            ServiceLocatorArgument::from_value(&locator)
                .unwrap()
                .values()
        )),
        norm(&Value::Array(php_array![
            "main" => Value::from(Reference::new("security.authenticator.oidc_login.main")),
        ]))
    );
}

#[test]
fn testRejectsNonHttpsProviderUri() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "http://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => "app.client_authentication",
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "must use HTTPS",
    );
}

#[rstest]
#[case::remote_http("http://provider.internal/.well-known/openid-configuration")]
#[case::relative_path("private/config")]
#[case::scheme_relative_url("//localhost/config")]
#[case::scheme_without_a_host("https:config")]
#[case::non_http_loopback_url("ftp://localhost/config")]
fn testRejectsNonHttpsDiscoveryUri(#[case] uri: &str) {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "discovery_uri" => uri,
                    "client_id" => "my-client-id",
                    "client_authentication" => "app.client_authentication",
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "The OIDC \"discovery_uri\" must use HTTPS",
    );
}

#[rstest]
#[case::https("https://metadata.example.com/config?tenant=app")]
#[case::uppercase_scheme("HTTPS://metadata.example.com/config")]
#[case::localhost("http://localhost:8080/config")]
#[case::ipv4_loopback("http://127.0.0.1:8080/config")]
#[case::ipv6_loopback("http://[::1]:8080/config")]
#[case::localhost_subdomain("http://provider.localhost/config")]
fn testAcceptsSecureDiscoveryUris(#[case] uri: &str) {
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "discovery_uri" => uri,
            "client_id" => "my-client-id",
            "client_authentication" => "none",
        ],
        &factory,
    )
    .unwrap();
    assert_eq!(item(&config, "discovery_uri"), Value::from(uri));
}

#[test]
fn testAcceptsAnUppercaseSchemeInTheProviderUri() {
    // a URI scheme is case-insensitive, and parse_url() returns it as it is written
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(
        php_array![
            "provider_uri" => "HTTPS://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    assert_eq!(
        item(&finalized_config, "provider_uri"),
        Value::from("HTTPS://provider.example.com")
    );
}

#[rstest]
#[case::localhost("http://localhost:8080")]
#[case::ipv4_loopback("http://127.0.0.1:8080")]
#[case::ipv6_loopback("http://[::1]:8080")]
#[case::localhost_subdomain("http://keycloak.localhost")]
fn testAllowsHttpProviderUriForLocalDevelopment(#[case] provider_uri: &str) {
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(
        php_array![
            "provider_uri" => provider_uri,
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    assert_eq!(
        item(&finalized_config, "provider_uri"),
        Value::from(provider_uri)
    );
}

#[test]
fn testRejectsATestDomainProviderUri() {
    // RFC 6761, Section 6.2 reserves ".test" without tying it to the loopback interface,
    // so the name resolves like any other and plain HTTP is not confidential there
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "http://keycloak.test",
                    "client_id" => "my-client-id",
                    "client_authentication" => "app.client_authentication",
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "The OIDC \"provider_uri\" must use HTTPS",
    );
}

#[test]
fn testPkceCanBeDisabled() {
    // e.g. for a provider that does not support PKCE yet
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "pkce" => php_array!["enabled" => false, "method" => "plain"],
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    assert_eq!(at(&item(&config, "pkce"), "enabled"), Value::Bool(false));
    let options = container
        .get_definition("security.authenticator.oidc_login.main")
        .unwrap()
        .argument(8)
        .unwrap();
    assert_eq!(at(&options, "pkce_enabled"), Value::Bool(false));
    assert_eq!(at(&options, "pkce_method"), Value::from("plain"));
}

#[test]
fn testIdTokenSignatureIsVerifiedByDefault() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    assert_eq!(
        at(&item(&config, "id_token_signature"), "required"),
        Value::Bool(true)
    );
    // "RS256" is the only algorithm OIDC Core 1.0 requires providers to support
    assert_eq!(
        at(&item(&config, "id_token_signature"), "algorithms"),
        Value::Array(php_array!["RS256"])
    );
    assert_eq!(
        at(
            &item(&config, "id_token_signature"),
            "enforce_key_usage_verification"
        ),
        Value::Bool(true)
    );
    let verifier = container
        .get_definition("security.authenticator.oidc_login.signature_verifier.main")
        .unwrap();
    assert_eq!(
        verifier.parent().as_deref(),
        Some("security.authenticator.oidc_login.signature_verifier")
    );
    // the firewall discovery document is where the JWKS URI is announced
    assert_eq!(
        id(&verifier.argument(0).unwrap()),
        "security.authenticator.oidc_login.discovery.main"
    );
    assert_eq!(
        verifier.argument(3).unwrap(),
        Value::Array(php_array!["RS256"])
    );
    assert_eq!(verifier.argument(4).unwrap(), Value::from(3600));
    assert_eq!(verifier.argument(5).unwrap(), Value::Bool(true));
    let authenticator = container
        .get_definition("security.authenticator.oidc_login.main")
        .unwrap();
    assert_eq!(
        id(&authenticator.argument(10).unwrap()),
        "security.authenticator.oidc_login.signature_verifier.main"
    );
}

#[test]
fn testIdTokenSignatureVerificationCanBeTurnedOff() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "id_token_signature" => php_array!["required" => false],
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    assert!(!container.has_definition("security.authenticator.oidc_login.signature_verifier.main"));
    let authenticator = container
        .get_definition("security.authenticator.oidc_login.main")
        .unwrap();
    assert!(authenticator.argument(10).unwrap().is_null());
}

#[test]
fn testIdTokenSignatureAlgorithmsAndKeyUsageAreConfigurable() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "discovery_cache_ttl" => 60,
            "id_token_signature" => php_array![
                "algorithms" => php_array!["ES256", "PS256"],
                "enforce_key_usage_verification" => false,
            ],
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    let verifier = container
        .get_definition("security.authenticator.oidc_login.signature_verifier.main")
        .unwrap();
    assert_eq!(
        verifier.argument(3).unwrap(),
        Value::Array(php_array!["ES256", "PS256"])
    );
    // the JWKS falls back to the discovery TTL when the provider advertises none
    assert_eq!(verifier.argument(4).unwrap(), Value::from(60));
    assert_eq!(verifier.argument(5).unwrap(), Value::Bool(false));
}

#[test]
fn testASingleIdTokenSignatureAlgorithmCanBeGivenAsAString() {
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "id_token_signature" => php_array!["algorithms" => "ES256"],
        ],
        &factory,
    )
    .unwrap();
    assert_eq!(
        at(&item(&config, "id_token_signature"), "algorithms"),
        Value::Array(php_array!["ES256"])
    );
}

#[test]
fn testTheClientAuthenticationServiceIsInjectedIntoTheClient() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let client = container
        .get_definition("security.authenticator.oidc_login.client.main")
        .unwrap();
    assert!(client.parent().is_some());
    assert_eq!(
        client.parent().as_deref(),
        Some("security.authenticator.oidc_login.client")
    );
    assert_eq!(
        id(&client.argument(1).unwrap()),
        "security.authenticator.oidc_login.discovery.main"
    );
    assert_eq!(client.argument(2).unwrap(), Value::from("my-client-id"));
    assert_eq!(
        id(&client.argument(3).unwrap()),
        "app.client_authentication"
    );
}

#[test]
fn testTheClientOfTheFirewallIsAutowirable() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "app.client_authentication",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_alias(concat!(
                "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcClientInterface",
                " $mainOidcClient"
            ))
            .unwrap()
            .id(),
        "security.authenticator.oidc_login.client.main"
    );
    assert_eq!(
        container
            .get_alias(concat!(
                ".Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcClientInterface",
                " $main"
            ))
            .unwrap()
            .id(),
        "security.authenticator.oidc_login.client.main"
    );
}

/// A public client points at the ready-made service rather than declaring one of its
/// own, as the "none" method has nothing to configure.
#[test]
fn testAPublicClientCanUseTheReadyMadeNoClientAuthenticationService() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "security.oauth2.client_authentication.none",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.oauth2.client_authentication.none")
            .unwrap()
            .class()
            .as_deref(),
        Some(NO_CLIENT_AUTHENTICATION)
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(3)
            .unwrap()),
        "security.oauth2.client_authentication.none"
    );
}

#[test]
fn testTheClientSecretBasicMethodIsBuiltFromTheConfiguration() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["client_secret_basic" => "my-client-secret"],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let client_authentication = container
        .get_definition("security.authenticator.oidc_login.client_authentication.main")
        .unwrap();
    assert!(client_authentication.parent().is_some());
    assert_eq!(
        client_authentication.parent().as_deref(),
        Some("security.oauth2.client_authentication.client_secret_basic")
    );
    assert_eq!(
        client_authentication.argument(0).unwrap(),
        Value::from("my-client-secret")
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(3)
            .unwrap()),
        "security.authenticator.oidc_login.client_authentication.main"
    );
}

#[test]
fn testTheClientSecretPostMethodIsBuiltFromTheConfiguration() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["client_secret_post" => "my-client-secret"],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let client_authentication = container
        .get_definition("security.authenticator.oidc_login.client_authentication.main")
        .unwrap();
    assert_eq!(
        client_authentication.parent().as_deref(),
        Some("security.oauth2.client_authentication.client_secret_post")
    );
    assert_eq!(
        client_authentication.argument(0).unwrap(),
        Value::from("my-client-secret")
    );
}

#[test]
fn testTheClientSecretJwtMethodIsBuiltFromTheConfiguration() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array![
            "client_secret_jwt" => php_array![
                "secret" => "my-client-secret",
                "algorithm" => "HS512",
                "lifetime" => 30,
            ],
        ],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let client_authentication = container
        .get_definition("security.authenticator.oidc_login.client_authentication.main")
        .unwrap();
    assert_eq!(
        client_authentication.parent().as_deref(),
        Some("security.oauth2.client_authentication.client_secret_jwt")
    );
    assert_eq!(
        client_authentication.argument(0).unwrap(),
        Value::from("my-client-secret")
    );
    assert_eq!(
        client_authentication.argument(1).unwrap(),
        Value::from("HS512")
    );
    assert_eq!(client_authentication.argument(2).unwrap(), Value::from(30));
}

#[test]
fn testTheClientSecretJwtMethodTakesTheSecretAlone() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["client_secret_jwt" => "my-client-secret"],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let client_authentication = container
        .get_definition("security.authenticator.oidc_login.client_authentication.main")
        .unwrap();
    assert_eq!(
        client_authentication.argument(0).unwrap(),
        Value::from("my-client-secret")
    );
    assert_eq!(
        client_authentication.argument(1).unwrap(),
        Value::from("HS256")
    );
    assert_eq!(client_authentication.argument(2).unwrap(), Value::from(60));
}

/// The key is configured as a JSON-encoded JWK, which an environment variable can carry,
/// and parsed by a definition of its own so that it stays a string until runtime.
#[test]
fn testThePrivateKeyJwtMethodIsBuiltFromTheConfiguration() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array![
            "private_key_jwt" => php_array!["key" => SIGNING_KEY, "algorithm" => "ES256", "lifetime" => 30],
        ],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let client_authentication = container
        .get_definition("security.authenticator.oidc_login.client_authentication.main")
        .unwrap();
    assert_eq!(
        client_authentication.parent().as_deref(),
        Some("security.oauth2.client_authentication.private_key_jwt")
    );
    assert_eq!(
        client_authentication.argument(1).unwrap(),
        Value::from("ES256")
    );
    assert_eq!(client_authentication.argument(2).unwrap(), Value::from(30));
    let signing_key = client_authentication.argument(0).unwrap();
    assert!(definition(&signing_key).parent().is_some());
    assert_eq!(
        definition(&signing_key).parent().as_deref(),
        Some("security.oauth2.client_authentication.private_key_jwt.signing_key")
    );
    assert_eq!(
        definition(&signing_key).argument(0).unwrap(),
        Value::from(SIGNING_KEY)
    );
}

/// An assertion names the issuer, which is the only value draft-ietf-oauth-rfc7523bis accepts.
/// The discovery of the firewall is what answers it, rather than the configured
/// `provider_uri`, because the two are compared ignoring a trailing slash and what a
/// provider verifies an audience against is the spelling it announces itself.
#[rstest]
#[case::private_key_jwt(php_array!["private_key_jwt" => php_array!["key" => SIGNING_KEY]])]
#[case::client_secret_jwt(php_array![
    "client_secret_jwt" => php_array!["secret" => "a-client-secret-of-thirty-two-by"],
])]
fn testAnAssertionNamesTheIssuerAsItsAudienceByDefault(#[case] method: PhpArray) {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => method,
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client_authentication.main")
            .unwrap()
            .argument(4)
            .unwrap()),
        "security.authenticator.oidc_login.discovery.main"
    );
}

/// The endpoint stays reachable for a provider that refuses the issuer.
/// OIDC Core 1.0, Section 9 let one expect it, so a deployment facing such a provider is not
/// left without a way to authenticate its client.
#[rstest]
#[case::private_key_jwt(php_array!["private_key_jwt" => php_array!["key" => SIGNING_KEY]])]
#[case::client_secret_jwt(php_array![
    "client_secret_jwt" => php_array!["secret" => "a-client-secret-of-thirty-two-by"],
])]
fn testAnAssertionNamesTheTokenEndpointWhenAskedTo(#[case] method: PhpArray) {
    let (name, options) = method.iter().next().unwrap();
    let mut options = options.as_array().cloned().unwrap();
    options.insert("audience", Value::from("token_endpoint"));
    let mut method = method.clone();
    method.insert(name.clone(), Value::Array(options));
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => method,
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert!(
        container
            .get_definition("security.authenticator.oidc_login.client_authentication.main")
            .unwrap()
            .argument(4)
            .unwrap()
            .is_null()
    );
}

#[test]
fn testAnAssertionRefusesAnAudienceThatIsNeitherOfTheTwo() {
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array![
            "private_key_jwt" => php_array![
                "key" => SIGNING_KEY,
                "audience" => "https://provider.example.com/other",
            ],
        ],
    ];
    assert_fails(
        || {
            process_config(config, &OidcLoginFactory::new())?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The value \"https://provider.example.com/other\" is not ",
            "allowed for path ",
            "\"oidc-login.client_authentication.private_key_jwt.audience\". ",
            "Permissible values: \"issuer\", \"token_endpoint\""
        ),
    );
}

#[test]
fn testThePrivateKeyJwtMethodTakesTheKeyAlone() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["private_key_jwt" => SIGNING_KEY],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let client_authentication = container
        .get_definition("security.authenticator.oidc_login.client_authentication.main")
        .unwrap();
    assert_eq!(
        definition(&client_authentication.argument(0).unwrap())
            .argument(0)
            .unwrap(),
        Value::from(SIGNING_KEY)
    );
    assert_eq!(
        client_authentication.argument(1).unwrap(),
        Value::from("RS256")
    );
    assert_eq!(client_authentication.argument(2).unwrap(), Value::from(60));
}

#[test]
fn testTheTlsClientAuthMethodTakesNoParameter() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_certificate" => "/certs/client.pem",
        "client_authentication" => php_array!["tls_client_auth" => true],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert!(
        !container.has_definition("security.authenticator.oidc_login.client_authentication.main")
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(3)
            .unwrap()),
        "security.oauth2.client_authentication.tls_client_auth"
    );
}

#[test]
fn testTheSelfSignedTlsClientAuthMethodTakesNoParameter() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_certificate" => "/certs/self-signed.pem",
        "client_authentication" => "self_signed_tls_client_auth",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(3)
            .unwrap()),
        "security.oauth2.client_authentication.self_signed_tls_client_auth"
    );
}

#[test]
fn testTheClientCertificateIsCarriedByTheRequestsOfTheOidcClientAlone() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_certificate" => php_array![
            "certificate" => "/certs/client.pem",
            "key" => "/certs/client.key",
            "passphrase" => "my-passphrase",
        ],
        "client_authentication" => php_array!["tls_client_auth" => true],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let client = container
        .get_definition("security.authenticator.oidc_login.client.main")
        .unwrap();
    assert_eq!(id(&client.argument(0).unwrap()), "http_client");
    assert_eq!(
        client.argument(4).unwrap(),
        Value::Array(php_array![
            "local_cert" => "/certs/client.pem",
            "local_pk" => "/certs/client.key",
            "passphrase" => "my-passphrase",
        ])
    );
}

#[test]
fn testTheClientCertificateTakesThePathAlone() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_certificate" => "/certs/client.pem",
        "client_authentication" => php_array!["client_secret_post" => "my-secret"],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(4)
            .unwrap(),
        Value::Array(php_array![
            "local_cert" => "/certs/client.pem",
            "local_pk" => Value::Null,
            "passphrase" => Value::Null,
        ])
    );
}

#[test]
fn testAClientCertificateWithoutAKeyDoesNotTakeTheKeyOfTheHttpClient() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_certificate" => "/certs/client.pem",
        "client_authentication" => "tls_client_auth",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let options = container
        .get_definition("security.authenticator.oidc_login.client.main")
        .unwrap()
        .argument(4)
        .unwrap();
    let http_client = MockHttpClient::with_factory(ResponseFactory::None);
    let http_client = HttpClientInterface::with_options(
        &http_client,
        php_array!["local_pk" => "/certs/other.key", "passphrase" => "other-passphrase"],
    )
    .unwrap();
    let request_options = Value::Array(
        http_client
            .request_mock(
                "POST",
                b"https://provider.example.com/token",
                options.as_array().cloned().unwrap(),
            )
            .unwrap()
            .get_request_options(),
    );
    assert_eq!(
        at(&request_options, "local_cert"),
        Value::from("/certs/client.pem")
    );
    assert!(at(&request_options, "local_pk").is_null());
    assert!(at(&request_options, "passphrase").is_null());
}

#[test]
fn testAClientMayPresentACertificateWithoutAuthenticatingWithIt() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_certificate" => "/certs/client.pem",
        "client_authentication" => php_array!["client_secret_basic" => "my-secret"],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(4)
            .unwrap(),
        Value::Array(php_array![
            "local_cert" => "/certs/client.pem",
            "local_pk" => Value::Null,
            "passphrase" => Value::Null,
        ])
    );
}

#[test]
fn testAClientWithoutACertificateSendsNoOptionOfItsOwn() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["client_secret_post" => "my-secret"],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(4)
            .unwrap(),
        Value::Array(PhpArray::new())
    );
}

#[test]
fn testOnlyTheAliasesOfTheRequestedEndpointsAreChecked() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_certificate" => "/certs/client.pem",
        "client_authentication" => "tls_client_auth",
        "user_data_source" => "userinfo",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let discovery = container
        .get_definition("security.authenticator.oidc_login.discovery.main")
        .unwrap();
    assert_eq!(
        discovery.argument(6).unwrap(),
        Value::Array(php_array![
            "authorization_endpoint",
            "token_endpoint",
            "userinfo_endpoint"
        ])
    );
    assert_eq!(
        discovery.argument(7).unwrap(),
        Value::Array(php_array!["token_endpoint", "userinfo_endpoint"])
    );
}

#[test]
fn testNoAliasIsCheckedWithoutAClientCertificate() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["client_secret_post" => "my-secret"],
        "user_data_source" => "userinfo",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.discovery.main")
            .unwrap()
            .argument(7)
            .unwrap(),
        Value::Array(PhpArray::new())
    );
}

#[rstest]
#[case::tls_client_auth(php_array!["tls_client_auth" => true])]
#[case::self_signed_tls_client_auth(php_array!["self_signed_tls_client_auth" => true])]
fn testRejectsAMutualTlsMethodWithoutACertificate(#[case] client_authentication: PhpArray) {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => client_authentication,
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The OIDC \"tls_client_auth\" and \"self_signed_tls_client_auth\" ",
            "methods require the \"client_certificate\" option."
        ),
    );
}

#[rstest]
#[case::tls_client_auth(php_array!["tls_client_auth" => false])]
#[case::self_signed_tls_client_auth(php_array!["self_signed_tls_client_auth" => false])]
fn testRejectsAMutualTlsMethodSetToFalse(#[case] client_authentication: PhpArray) {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_certificate" => "/certs/client.pem",
                    "client_authentication" => client_authentication,
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "options only take true",
    );
}

/// Each assertion method takes the algorithms it can be signed with and no other, so that
/// a shared secret never keys an asymmetric signature nor a private key a MAC.
#[rstest]
#[case::an_asymmetric_algorithm_for_client_secret_jwt(php_array![
    "client_secret_jwt" => php_array!["secret" => "my-client-secret", "algorithm" => "RS256"],
], concat!("The value \"RS256\" is not allowed for path ", "\"oidc-login.client_authentication.client_secret_jwt.algorithm\".", " Permissible values: \"HS256\", \"HS384\", \"HS512\"."))]
#[case::a_mac_algorithm_for_private_key_jwt(php_array![
    "private_key_jwt" => php_array!["key" => SIGNING_KEY, "algorithm" => "HS256"],
], concat!("The value \"HS256\" is not allowed for path ", "\"oidc-login.client_authentication.private_key_jwt.algorithm\".", " Permissible values: \"RS256\", \"RS384\", \"RS512\", \"ES256\", ", "\"ES384\", \"ES512\", \"PS256\", \"PS384\", \"PS512\"."))]
fn testRejectsAnAlgorithmTheAssertionMethodDoesNotAllow(
    #[case] client_authentication: PhpArray,
    #[case] message: &str,
) {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => client_authentication,
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        message,
    );
}

#[rstest]
#[case::client_secret_jwt(php_array![
    "client_secret_jwt" => php_array!["secret" => "my-client-secret", "lifetime" => 0],
], concat!("The value 0 is too small for path ", "\"oidc-login.client_authentication.client_secret_jwt.lifetime\".", " Should be greater than or equal to 1"))]
#[case::private_key_jwt(php_array![
    "private_key_jwt" => php_array!["key" => SIGNING_KEY, "lifetime" => 0],
], concat!("The value 0 is too small for path ", "\"oidc-login.client_authentication.private_key_jwt.lifetime\". ", "Should be greater than or equal to 1"))]
fn testRejectsAnAssertionLifetimeThatIsNotPositive(
    #[case] client_authentication: PhpArray,
    #[case] message: &str,
) {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => client_authentication,
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        message,
    );
}

/// Each firewall gets its own client authentication, as two of them authenticate at two
/// providers with two secrets.
#[test]
fn testTwoFirewallsGetTwoClientAuthentications() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(
            php_array![
                "provider_uri" => "https://provider.example.com",
                "client_id" => "my-client-id",
                "client_authentication" => php_array!["client_secret_basic" => "main-secret"],
            ],
            &factory,
        )
        .unwrap(),
        "userprovider",
    )
    .unwrap();
    create(
        &factory,
        &mut container,
        "admin",
        &process_config(
            php_array![
                "provider_uri" => "https://other.example.com",
                "client_id" => "my-other-client-id",
                "client_authentication" => php_array!["client_secret_post" => "admin-secret"],
            ],
            &factory,
        )
        .unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.client_authentication.main")
            .unwrap()
            .argument(0)
            .unwrap(),
        Value::from("main-secret")
    );
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.client_authentication.admin")
            .unwrap()
            .argument(0)
            .unwrap(),
        Value::from("admin-secret")
    );
}

/// "none" is the one method taking no parameter, so it is the one a bare string may name
/// without being taken for a service id.
#[test]
fn testTheNoneShorthandDeclaresAPublicClient() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => "none",
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert!(
        !container.has_definition("security.authenticator.oidc_login.client_authentication.main")
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(3)
            .unwrap()),
        "security.oauth2.client_authentication.none"
    );
}

#[test]
fn testTheNoneMappingDeclaresAPublicClient() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["none" => true],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(3)
            .unwrap()),
        "security.oauth2.client_authentication.none"
    );
}

/// Every shape the `client_authentication` node accepts, and the service each one ends up
/// injecting into the OIDC client.
#[rstest]
#[case::client_secret_basic(Value::Array(php_array!["client_secret_basic" => "my-client-secret"]), "security.authenticator.oidc_login.client_authentication.main", PhpArray::new())]
#[case::client_secret_post(Value::Array(php_array!["client_secret_post" => "my-client-secret"]), "security.authenticator.oidc_login.client_authentication.main", PhpArray::new())]
#[case::client_secret_jwt(Value::Array(php_array!["client_secret_jwt" => "my-client-secret"]), "security.authenticator.oidc_login.client_authentication.main", PhpArray::new())]
#[case::client_secret_jwt_as_a_mapping(Value::Array(php_array![
    "client_secret_jwt" => php_array!["secret" => "my-client-secret", "algorithm" => "HS384"],
]), "security.authenticator.oidc_login.client_authentication.main", PhpArray::new())]
#[case::private_key_jwt(Value::Array(php_array!["private_key_jwt" => SIGNING_KEY]), "security.authenticator.oidc_login.client_authentication.main", PhpArray::new())]
#[case::private_key_jwt_as_a_mapping(Value::Array(php_array![
    "private_key_jwt" => php_array!["key" => SIGNING_KEY, "algorithm" => "ES256"],
]), "security.authenticator.oidc_login.client_authentication.main", PhpArray::new())]
#[case::none_as_a_mapping(Value::Array(php_array!["none" => true]), "security.oauth2.client_authentication.none", PhpArray::new())]
#[case::none_as_a_null_mapping(Value::Array(php_array!["none" => Value::Null]), "security.oauth2.client_authentication.none", PhpArray::new())]
#[case::none_as_a_string(
    Value::from("none"),
    "security.oauth2.client_authentication.none",
    PhpArray::new()
)]
#[case::tls_client_auth_as_a_mapping(Value::Array(php_array!["tls_client_auth" => true]), "security.oauth2.client_authentication.tls_client_auth", php_array!["client_certificate" => "/certs/client.pem"])]
#[case::tls_client_auth_as_a_null_mapping(Value::Array(php_array!["tls_client_auth" => Value::Null]), "security.oauth2.client_authentication.tls_client_auth", php_array!["client_certificate" => "/certs/client.pem"])]
#[case::tls_client_auth_as_a_string(Value::from("tls_client_auth"), "security.oauth2.client_authentication.tls_client_auth", php_array!["client_certificate" => "/certs/client.pem"])]
#[case::self_signed_tls_client_auth_as_a_mapping(Value::Array(php_array!["self_signed_tls_client_auth" => true]), "security.oauth2.client_authentication.self_signed_tls_client_auth", php_array!["client_certificate" => "/certs/client.pem"])]
#[case::self_signed_tls_client_auth_as_a_string(Value::from("self_signed_tls_client_auth"), "security.oauth2.client_authentication.self_signed_tls_client_auth", php_array!["client_certificate" => "/certs/client.pem"])]
#[case::a_service_as_a_mapping(Value::Array(php_array!["id" => "app.client_authentication"]), "app.client_authentication", PhpArray::new())]
#[case::a_service_as_a_string(
    Value::from("app.client_authentication"),
    "app.client_authentication",
    PhpArray::new()
)]
fn testEveryAcceptedShapeOfTheClientAuthenticationNode(
    #[case] client_authentication: Value,
    #[case] expected_service_id: &str,
    #[case] extra_config: PhpArray,
) {
    let mut container = container();
    let config = union(
        extra_config,
        &php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => client_authentication,
        ],
    );
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(3)
            .unwrap()),
        expected_service_id
    );
}

#[test]
fn testRejectsSeveralClientAuthenticationMethods() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => php_array!["client_secret_basic" => "my-client-secret", "none" => true],
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "Exactly one OIDC \"client_authentication\" method must be configured",
    );
}

#[test]
fn testRejectsAnEmptyClientAuthenticationMapping() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => PhpArray::new(),
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "Exactly one OIDC \"client_authentication\" method must be configured",
    );
}

#[test]
fn testRejectsAnEmptyClientSecret() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => php_array!["client_secret_basic" => ""],
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "",
    );
}

#[test]
fn testRejectsTheNoneMethodSetToFalse() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => php_array!["none" => false],
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "The OIDC \"client_authentication.none\" option only takes true",
    );
}

/// The two rules a public client cannot bend are checked while the container compiles for
/// every method this bundle builds itself, so that the message names the firewall and a key
/// that can be grepped for in the configuration.
#[test]
fn testAPublicClientCannotDisablePkceAtCompileTime() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => "none",
                    "pkce" => php_array!["enabled" => false],
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "The OIDC \"pkce.enabled\" option cannot be false for a public client",
    );
}

#[test]
fn testAPublicClientCannotDisableTheIdTokenSignatureCheckAtCompileTime() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => php_array!["none" => true],
                    "id_token_signature" => php_array!["required" => false],
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "The OIDC \"id_token_signature.required\" option cannot be ",
            "false for a public client"
        ),
    );
}

/// A service only reports its method once built, so the same two rules are left to the
/// constructor of the authenticator, which is what catches a custom implementation
/// authenticating with "none".
#[test]
fn testAClientAuthenticationServiceLeavesTheTwoRulesToTheAuthenticator() {
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "pkce" => php_array!["enabled" => false],
            "id_token_signature" => php_array!["required" => false],
        ],
        &factory,
    )
    .unwrap();
    assert_eq!(
        at(&item(&finalized_config, "pkce"), "enabled"),
        Value::Bool(false)
    );
    assert_eq!(
        at(&item(&finalized_config, "id_token_signature"), "required"),
        Value::Bool(false)
    );
}

#[test]
fn testRejectsAMissingClientAuthentication() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        concat!(
            "child config \"client_authentication\" under \"oidc-login\" must ",
            "be configured"
        ),
    );
}

#[test]
fn testRejectsAnEmptyClientAuthentication() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => "",
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "",
    );
}

#[test]
fn testAConfidentialClientMayTurnTheIdTokenSignatureVerificationOff() {
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "id_token_signature" => php_array!["required" => false],
        ],
        &factory,
    )
    .unwrap();
    assert_eq!(
        at(&item(&finalized_config, "id_token_signature"), "required"),
        Value::Bool(false)
    );
}

#[test]
fn testClaimsSourceAndUserIdentifierDefaults() {
    let factory = OidcLoginFactory::new();
    let finalized_config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    assert_eq!(
        item(&finalized_config, "user_data_source"),
        Value::from("userinfo")
    );
    assert_eq!(
        item(&finalized_config, "user_identifier_claim"),
        Value::from("sub")
    );
}

#[test]
fn testClaimsMayBeSourcedFromTheIdToken() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "user_data_source" => "id_token",
            "user_identifier_claim" => "email",
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    let options = container
        .get_definition("security.authenticator.oidc_login.main")
        .unwrap()
        .argument(8)
        .unwrap();
    assert_eq!(at(&options, "user_data_source"), Value::from("id_token"));
    assert_eq!(at(&options, "user_identifier_claim"), Value::from("email"));
}

#[test]
fn testUserinfoEndpointRequiredWithTheUserinfoClaimsSource() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.discovery.main")
            .unwrap()
            .argument(6)
            .unwrap(),
        Value::Array(php_array![
            "authorization_endpoint",
            "token_endpoint",
            "userinfo_endpoint"
        ])
    );
}

#[test]
fn testUserinfoEndpointNotRequiredWithTheIdTokenClaimsSource() {
    // a provider putting the claims in the ID token does not necessarily announce
    // any UserInfo endpoint, so the discovery must not require one then
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "user_data_source" => "id_token",
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.discovery.main")
            .unwrap()
            .argument(6)
            .unwrap(),
        Value::Array(php_array!["authorization_endpoint", "token_endpoint"])
    );
}

#[test]
fn testTokenRefresherIsAlwaysWired() {
    // the refresh token is kept on the security token whatever the configuration, so
    // an application renewing the access token by itself needs no option turned on
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    let refresher = container
        .get_definition("security.authenticator.oidc_login.token_refresher.main")
        .unwrap();
    assert_eq!(
        id(&refresher.argument(0).unwrap()),
        "security.authenticator.oidc_login.client.main"
    );
    assert_eq!(
        id(&refresher.argument(1).unwrap()),
        "security.authenticator.oidc_login.discovery.main"
    );
    assert_eq!(
        id(&refresher.argument(2).unwrap()),
        "security.authenticator.oidc_login.id_token.main"
    );
    assert_eq!(refresher.argument(3).unwrap(), Value::from("my-client-id"));
    assert_eq!(
        id(&refresher.argument(4).unwrap()),
        "security.authenticator.oidc_login.signature_verifier.main"
    );
    assert_eq!(refresher.argument(5).unwrap(), Value::from(30));
    assert_eq!(refresher.argument(7).unwrap(), Value::from("main"));
}

#[test]
fn testTokenRefresherVerifiesNoSignatureWhenTheAuthenticatorDoesNot() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "id_token_signature" => php_array!["required" => false],
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    assert!(
        container
            .get_definition("security.authenticator.oidc_login.token_refresher.main")
            .unwrap()
            .argument(4)
            .unwrap()
            .is_null()
    );
}

#[test]
fn testTokenRefreshListenerIsNotRegisteredByDefault() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    assert_eq!(
        factory
            .create_listeners(&mut container, "main", &config)
            .unwrap()
            .unwrap(),
        Vec::<String>::new()
    );
    assert!(
        !container.has_definition("security.authenticator.oidc_login.token_refresh_listener.main")
    );
}

#[test]
fn testTokenRefreshListenerIsRegisteredWhenEnabled() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "refresh_access_token" => php_array!["enabled" => true, "leeway" => 60],
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    assert_eq!(
        factory
            .create_listeners(&mut container, "main", &config)
            .unwrap()
            .unwrap(),
        ["security.authenticator.oidc_login.token_refresh_listener.main"]
    );
    let listener = container
        .get_definition("security.authenticator.oidc_login.token_refresh_listener.main")
        .unwrap();
    assert_eq!(
        id(&listener.argument(1).unwrap()),
        "security.authenticator.oidc_login.token_refresher.main"
    );
    assert_eq!(
        container
            .get_definition("security.authenticator.oidc_login.token_refresher.main")
            .unwrap()
            .argument(5)
            .unwrap(),
        Value::from(60)
    );
}

#[test]
fn testRejectsANegativeLeeway() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => "app.client_authentication",
                    "refresh_access_token" => php_array!["enabled" => true, "leeway" => -1],
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "",
    );
}

#[test]
fn testTheConfiguredHttpClientIsUsedForEveryCallToTheProvider() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "http_client" => "oidc.client",
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.discovery.main")
            .unwrap()
            .argument(0)
            .unwrap()),
        "oidc.client"
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(0)
            .unwrap()),
        "oidc.client"
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.signature_verifier.main")
            .unwrap()
            .argument(2)
            .unwrap()),
        "oidc.client"
    );
}

#[test]
fn testTheConfiguredHttpClientIsUsedWhenTheIdTokenSignatureIsNotVerified() {
    let mut container = container();
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
            "id_token_signature" => php_array!["required" => false],
            "http_client" => "oidc.client",
        ],
        &factory,
    )
    .unwrap();
    create(&factory, &mut container, "main", &config, "userprovider").unwrap();
    assert!(!container.has_definition("security.authenticator.oidc_login.signature_verifier.main"));
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.discovery.main")
            .unwrap()
            .argument(0)
            .unwrap()),
        "oidc.client"
    );
    assert_eq!(
        id(&container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(0)
            .unwrap()),
        "oidc.client"
    );
}

#[test]
fn testTheHttpClientDefaultsToNull() {
    let factory = OidcLoginFactory::new();
    let config = process_config(
        php_array![
            "provider_uri" => "https://provider.example.com",
            "client_id" => "my-client-id",
            "client_authentication" => "app.client_authentication",
        ],
        &factory,
    )
    .unwrap();
    assert!(item(&config, "http_client").is_null());
}

#[test]
fn testRejectsAnEmptyHttpClient() {
    let factory = OidcLoginFactory::new();
    assert_fails(
        || {
            process_config(
                php_array![
                    "provider_uri" => "https://provider.example.com",
                    "client_id" => "my-client-id",
                    "client_authentication" => "app.client_authentication",
                    "http_client" => "",
                ],
                &factory,
            )?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "",
    );
}

/// The proof factory reaches both the client, which signs the requests it makes, and the
/// authenticator, which names the key in the authorization request.
#[test]
fn testTheDpopProofFactoryIsBuiltFromTheConfiguration() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["client_secret_basic" => "a-secret"],
        "dpop" => php_array!["key" => SIGNING_KEY, "algorithm" => "ES256"],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    let proof_factory = container
        .get_definition("security.authenticator.oidc_login.dpop.main")
        .unwrap();
    assert_eq!(
        proof_factory.parent().as_deref(),
        Some("security.oauth2.dpop.proof_factory")
    );
    assert_eq!(proof_factory.argument(1).unwrap(), Value::from("ES256"));
    assert_eq!(
        definition(&proof_factory.argument(0).unwrap())
            .argument(0)
            .unwrap(),
        Value::from(SIGNING_KEY)
    );
    for (service, argument) in [
        ("security.authenticator.oidc_login.client.main", 5),
        ("security.authenticator.oidc_login.main", 13),
    ] {
        assert_eq!(
            id(&container
                .get_definition(service)
                .unwrap()
                .argument(argument)
                .unwrap()),
            "security.authenticator.oidc_login.dpop.main"
        );
    }
}

/// A firewall that binds nothing to a key asks for the bearer token the client defaults to.
#[test]
fn testNoDpopProofFactoryIsWiredWithoutDpop() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["client_secret_basic" => "a-secret"],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert!(!container.has_definition("security.authenticator.oidc_login.dpop.main"));
    assert!(
        container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(5)
            .unwrap()
            .is_null()
    );
    assert!(
        container
            .get_definition("security.authenticator.oidc_login.main")
            .unwrap()
            .argument(13)
            .unwrap()
            .is_null()
    );
}

#[test]
fn testTheDpopNodeTakesTheKeyAlone() {
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["client_secret_basic" => "a-secret"],
        "dpop" => SIGNING_KEY,
    ];
    let finalized = process_config(config, &OidcLoginFactory::new()).unwrap();
    assert_eq!(
        at(&item(&finalized, "dpop"), "key"),
        Value::from(SIGNING_KEY)
    );
    assert_eq!(
        at(&item(&finalized, "dpop"), "algorithm"),
        Value::from("ES256")
    );
}

/// Nothing is bound to a key unless the firewall says so.
#[test]
fn testNothingIsWiredForDpopByDefault() {
    let mut container = container();
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["client_secret_basic" => "a-secret"],
    ];
    let factory = OidcLoginFactory::new();
    create(
        &factory,
        &mut container,
        "main",
        &process_config(config, &factory).unwrap(),
        "userprovider",
    )
    .unwrap();
    assert!(!container.has_definition("security.authenticator.oidc_login.dpop.main"));
    assert!(
        container
            .get_definition("security.authenticator.oidc_login.client.main")
            .unwrap()
            .argument(5)
            .unwrap()
            .is_null()
    );
    assert!(
        container
            .get_definition("security.authenticator.oidc_login.main")
            .unwrap()
            .argument(13)
            .unwrap()
            .is_null()
    );
}

/// RFC 9449, Section 4.2 excludes symmetric algorithms.
#[test]
fn testTheDpopNodeRefusesAMacAlgorithm() {
    let config = php_array![
        "provider_uri" => "https://provider.example.com",
        "client_id" => "my-client-id",
        "client_authentication" => php_array!["client_secret_basic" => "a-secret"],
        "dpop" => php_array!["key" => SIGNING_KEY, "algorithm" => "HS256"],
    ];
    assert_fails(
        || {
            process_config(config, &OidcLoginFactory::new())?;
            Ok(())
        },
        INVALID_CONFIGURATION_EXCEPTION,
        "The value \"HS256\" is not allowed for path \"oidc-login.dpop.algorithm\".",
    );
}
