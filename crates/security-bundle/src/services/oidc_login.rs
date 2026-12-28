//! The run-time constructors of the services of
//! `security_authenticator_oidc_login.php` (feature `oidc`): the client
//! authentication methods, the provider's discovery, client and token
//! checks, and the authenticator and the listeners that use them.
//!
//! An application's own client authentication is made a service with the
//! class's [`client_authentication`].
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_cache::adapter::SharedAdapter;
use symfony_cache::dependency_injection::pool_of;
use symfony_clock::PsrClockInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::service_object::{initialize_lazy_object, is_lazy_object};
use symfony_event_dispatcher::dependency_injection::{CallableObject, full_dispatcher_of};
use symfony_http_kernel::services::argument;
use symfony_security_http::authenticator::oidc::{
    OidcClient, OidcClientInterface, OidcIdToken, OidcSignatureVerifier,
    OidcSignatureVerifierOptions, OidcTokenRefresher,
};
use symfony_security_http::authenticator::oidc_login_authenticator::{
    self, OidcLoginAuthenticator, OidcLoginAuthenticatorArguments,
};
use symfony_security_http::event_listener::oidc_back_channel_logout_listener::{
    self, OidcBackChannelLogoutListener,
};
use symfony_security_http::event_listener::oidc_end_session_listener::{
    self, OidcEndSessionListener,
};
use symfony_security_http::firewall::oidc_token_refresh_listener::{
    OIDC_TOKEN_REFRESH_LISTENER, OidcTokenRefreshListener,
};
use symfony_security_http::oauth2::client_authentication::{
    ClientAuthenticationInterface, ClientSecretBasic, ClientSecretJwt, ClientSecretPost,
    NoClientAuthentication, PrivateKeyJwt, SelfSignedTlsClientAuth, TlsClientAuth,
};
use symfony_security_http::oauth2::dpop::DpopProofFactory;
use symfony_security_http::oidc::{
    OidcBackChannelLogout, OidcDiscovery, OidcDiscoveryOptions, OidcEndedSessions, OidcLogoutToken,
};

use super::authenticators::{
    arc, authenticator, failure_handler_of, http_utils, success_handler_of,
};
use super::object::ServiceObject;
use super::oidc::{
    CACHE_INTERFACE, HTTP_CLIENT_INTERFACE, JWK_CLASS, container_error, discovery_cache_of,
    http_client_of, jwk_of,
};
use super::{
    USER_PROVIDER_INTERFACES, clock, int, listener, logger, optional, required, string, subscriber,
    token_storage_argument, type_error, user_provider_of,
};

const DISCOVERY: &str = "Symfony\\Component\\Security\\Http\\Oidc\\OidcDiscovery";
const SIGNATURE_VERIFIER: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcSignatureVerifier";
const ID_TOKEN: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcIdToken";
const CLIENT: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcClient";
const CLIENT_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcClientInterface";
const TOKEN_REFRESHER: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Oidc\\OidcTokenRefresher";
const LOGOUT_TOKEN: &str = "Symfony\\Component\\Security\\Http\\Oidc\\OidcLogoutToken";
const ENDED_SESSIONS: &str = "Symfony\\Component\\Security\\Http\\Oidc\\OidcEndedSessions";
const BACK_CHANNEL_LOGOUT: &str = "Symfony\\Component\\Security\\Http\\Oidc\\OidcBackChannelLogout";
const DPOP_PROOF_FACTORY: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\Dpop\\DpopProofFactory";
const CLIENT_AUTHENTICATION_INTERFACE: &str = "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\ClientAuthenticationInterface";
const NO_CLIENT_AUTHENTICATION: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\NoClientAuthentication";
const CLIENT_SECRET_BASIC: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\ClientSecretBasic";
const CLIENT_SECRET_POST: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\ClientSecretPost";
const CLIENT_SECRET_JWT: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\ClientSecretJwt";
const PRIVATE_KEY_JWT: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\PrivateKeyJwt";
const TLS_CLIENT_AUTH: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\TlsClientAuth";
const SELF_SIGNED_TLS_CLIENT_AUTH: &str =
    "Symfony\\Component\\Security\\Http\\OAuth2\\ClientAuthentication\\SelfSignedTlsClientAuth";
const SUCCESS_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationSuccessHandlerInterface";
const FAILURE_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationFailureHandlerInterface";

/// `OidcLogoutToken` is given to the logout by value: the service keeps
/// its arguments.
struct LogoutTokenService {
    clock: Arc<dyn PsrClockInterface>,
    drift: i64,
}

/// A client authentication service of class `class`.
pub fn client_authentication(
    class: &str,
    authentication: Arc<dyn ClientAuthenticationInterface>,
) -> Value {
    ServiceObject::value(class, &[CLIENT_AUTHENTICATION_INTERFACE], authentication)
}

/// The `$clock` argument at the first position, which is not optional.
fn required_clock(arguments: &PhpArray, class: &str) -> Result<Arc<dyn PsrClockInterface>> {
    clock(arguments, class, 0, "clock")?.ok_or_else(|| {
        type_error(
            class,
            0,
            "clock",
            "Psr\\Clock\\ClockInterface",
            &Value::Null,
        )
    })
}

/// An array argument, empty for another value.
fn array(arguments: &PhpArray, position: i64, name: &str) -> PhpArray {
    argument(arguments, position, name)
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The strings of an array argument.
fn strings(arguments: &PhpArray, position: i64, name: &str) -> Vec<String> {
    array(arguments, position, name)
        .values()
        .filter_map(Value::to_php_string)
        .map(|value| value.to_string_lossy().into_owned())
        .collect()
}

/// `$arguments`, with the lazy services of the OIDC login created: their
/// constructors only keep what they get, so making them now or at their
/// first use is the same.
fn made(arguments: &PhpArray) -> Result<PhpArray> {
    let mut made = arguments.clone();
    for (key, value) in arguments {
        if is_lazy_object(value)
            && [DISCOVERY, CLIENT, SIGNATURE_VERIFIER].contains(&value.debug_type().as_str())
        {
            made.insert(key.clone(), initialize_lazy_object(value)?);
        }
    }
    Ok(made)
}

/// Declares to `registry` the constructor of `class`.
fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    super::add(registry, class, move |arguments| {
        constructor(&made(arguments)?)
    });
}

/// Declares to `registry` the constructors of these services.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    register_client_authentications(registry);
    register_provider_classes(registry);
    register_firewall_classes(registry);
}

/// The client authentication methods and the `DPoP` proofs.
fn register_client_authentications(registry: &mut ClassRegistry) {
    // `new NoClientAuthentication()`.
    add(registry, NO_CLIENT_AUTHENTICATION, |arguments| {
        let class = NO_CLIENT_AUTHENTICATION;
        let _ = arguments;
        Ok(client_authentication(
            class,
            Arc::new(NoClientAuthentication),
        ))
    });
    // `new TlsClientAuth()`.
    add(registry, TLS_CLIENT_AUTH, |arguments| {
        let class = TLS_CLIENT_AUTH;
        let _ = arguments;
        Ok(client_authentication(class, Arc::new(TlsClientAuth)))
    });
    // `new SelfSignedTlsClientAuth()`.
    add(registry, SELF_SIGNED_TLS_CLIENT_AUTH, |arguments| {
        let class = SELF_SIGNED_TLS_CLIENT_AUTH;
        let _ = arguments;
        Ok(client_authentication(
            class,
            Arc::new(SelfSignedTlsClientAuth),
        ))
    });
    // `new ClientSecretBasic($clientSecret)`.
    add(registry, CLIENT_SECRET_BASIC, |arguments| {
        let class = CLIENT_SECRET_BASIC;
        let authentication =
            ClientSecretBasic::new(string(arguments, 0, "clientSecret").unwrap_or_default())
                .map_err(container_error)?;
        Ok(client_authentication(class, Arc::new(authentication)))
    });
    // `new ClientSecretPost($clientSecret)`.
    add(registry, CLIENT_SECRET_POST, |arguments| {
        let class = CLIENT_SECRET_POST;
        let authentication =
            ClientSecretPost::new(string(arguments, 0, "clientSecret").unwrap_or_default())
                .map_err(container_error)?;
        Ok(client_authentication(class, Arc::new(authentication)))
    });
    // `new ClientSecretJwt($clientSecret, $algorithm, $lifetime, $clock,
    // $discovery)`.
    add(registry, CLIENT_SECRET_JWT, |arguments| {
        let class = CLIENT_SECRET_JWT;
        let authentication = ClientSecretJwt::new(
            &string(arguments, 0, "clientSecret").unwrap_or_default(),
            &string(arguments, 1, "algorithm").unwrap_or_else(|| "HS256".to_owned()),
            int(arguments, 2, "lifetime", 60),
            clock(arguments, class, 3, "clock")?,
            optional(
                arguments,
                class,
                4,
                "discovery",
                DISCOVERY,
                ServiceObject::<OidcDiscovery>::of,
            )?,
        )
        .map_err(container_error)?;
        Ok(client_authentication(class, Arc::new(authentication)))
    });
    // `new PrivateKeyJwt($signingKey, $algorithm, $lifetime, $clock,
    // $discovery)`.
    add(registry, PRIVATE_KEY_JWT, |arguments| {
        let class = PRIVATE_KEY_JWT;
        let key = required(arguments, class, 0, "signingKey", JWK_CLASS, jwk_of)?;
        let authentication = PrivateKeyJwt::new(
            (*key).clone(),
            &string(arguments, 1, "algorithm").unwrap_or_else(|| "RS256".to_owned()),
            int(arguments, 2, "lifetime", 60),
            clock(arguments, class, 3, "clock")?,
            optional(
                arguments,
                class,
                4,
                "discovery",
                DISCOVERY,
                ServiceObject::<OidcDiscovery>::of,
            )?,
        )
        .map_err(container_error)?;
        Ok(client_authentication(class, Arc::new(authentication)))
    });
    // `new DpopProofFactory($signingKey, $algorithm, $clock)`.
    add(registry, DPOP_PROOF_FACTORY, |arguments| {
        let class = DPOP_PROOF_FACTORY;
        let key = required(arguments, class, 0, "signingKey", JWK_CLASS, jwk_of)?;
        let factory = DpopProofFactory::new(
            (*key).clone(),
            &string(arguments, 1, "algorithm").unwrap_or_else(|| "ES256".to_owned()),
            clock(arguments, class, 2, "clock")?,
        )
        .map_err(container_error)?;
        Ok(ServiceObject::value(class, &[], Arc::new(factory)))
    });
}

/// What reads the provider.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
fn register_provider_classes(registry: &mut ClassRegistry) {
    // `new OidcDiscovery($httpClient, $cache, $openIdConfigurationUrl,
    // $issuer, $cacheTtl, $cacheKey, $checkedEndpoints,
    // $checkedMtlsAliases)`.
    add(registry, DISCOVERY, |arguments| {
        let class = DISCOVERY;
        let ttl = argument(arguments, 4, "cacheTtl");
        let discovery = OidcDiscovery::new(
            required(
                arguments,
                class,
                0,
                "httpClient",
                HTTP_CLIENT_INTERFACE,
                http_client_of,
            )?,
            required(
                arguments,
                class,
                1,
                "cache",
                CACHE_INTERFACE,
                discovery_cache_of,
            )?,
            OidcDiscoveryOptions {
                open_id_configuration_url: string(arguments, 2, "openIdConfigurationUrl")
                    .unwrap_or_else(|| ".well-known/openid-configuration".to_owned()),
                issuer: string(arguments, 3, "issuer"),
                cache_ttl: (!ttl.is_null())
                    .then(|| php2rs_compatibility_tools::value::ops::to_int(&ttl)),
                cache_key: string(arguments, 5, "cacheKey"),
                checked_endpoints: strings(arguments, 6, "checkedEndpoints"),
                checked_mtls_aliases: strings(arguments, 7, "checkedMtlsAliases"),
            },
        );
        Ok(ServiceObject::with_methods(
            class,
            &["Symfony\\Contracts\\Service\\ResetInterface"],
            Arc::new(discovery),
            &[("reset", |discovery: &OidcDiscovery, _| {
                discovery.reset();
                Ok(Value::Null)
            })],
        ))
    });
    // `new OidcSignatureVerifier($discovery, $jwksCache, $httpClient,
    // $algorithms, $jwksCacheTtl, $enforceKeyUsageVerification, $clock)`.
    add(registry, SIGNATURE_VERIFIER, |arguments| {
        let class = SIGNATURE_VERIFIER;
        let enforce = argument(arguments, 5, "enforceKeyUsageVerification");
        let verifier = OidcSignatureVerifier::new(
            required(
                arguments,
                class,
                0,
                "discovery",
                DISCOVERY,
                ServiceObject::<OidcDiscovery>::of,
            )?,
            required(
                arguments,
                class,
                1,
                "jwksCache",
                CACHE_INTERFACE,
                discovery_cache_of,
            )?,
            required(
                arguments,
                class,
                2,
                "httpClient",
                HTTP_CLIENT_INTERFACE,
                http_client_of,
            )?,
            OidcSignatureVerifierOptions {
                algorithms: strings(arguments, 3, "algorithms"),
                jwks_cache_ttl: int(arguments, 4, "jwksCacheTtl", 3600),
                enforce_key_usage_verification: enforce.is_null() || enforce.is_truthy(),
                clock: clock(arguments, class, 6, "clock")?,
            },
        );
        Ok(ServiceObject::value(class, &[], Arc::new(verifier)))
    });
    // `new OidcIdToken($clock, $allowedTimeDrift)`.
    add(registry, ID_TOKEN, |arguments| {
        let class = ID_TOKEN;
        Ok(ServiceObject::value(
            class,
            &[],
            Arc::new(OidcIdToken::new(
                required_clock(arguments, class)?,
                int(arguments, 1, "allowedTimeDrift", 0),
            )),
        ))
    });
    // `new OidcLogoutToken($clock, $allowedTimeDrift)`.
    add(registry, LOGOUT_TOKEN, |arguments| {
        let class = LOGOUT_TOKEN;
        let clock = required_clock(arguments, class)?;
        let drift = int(arguments, 1, "allowedTimeDrift", 0);
        Ok(ServiceObject::value(
            class,
            &[],
            Arc::new(LogoutTokenService { clock, drift }),
        ))
    });
    // `new OidcClient($httpClient, $discovery, $clientId,
    // $clientAuthentication, $certificateOptions, $dpopProofFactory)`.
    add(registry, CLIENT, |arguments| {
        let class = CLIENT;
        let client = OidcClient::new(
            required(
                arguments,
                class,
                0,
                "httpClient",
                HTTP_CLIENT_INTERFACE,
                http_client_of,
            )?,
            required(
                arguments,
                class,
                1,
                "discovery",
                DISCOVERY,
                ServiceObject::<OidcDiscovery>::of,
            )?,
            string(arguments, 2, "clientId").unwrap_or_default(),
            required(
                arguments,
                class,
                3,
                "clientAuthentication",
                CLIENT_AUTHENTICATION_INTERFACE,
                ServiceObject::<dyn ClientAuthenticationInterface>::of,
            )?,
            array(arguments, 4, "certificateOptions"),
            optional(
                arguments,
                class,
                5,
                "dpopProofFactory",
                DPOP_PROOF_FACTORY,
                ServiceObject::<DpopProofFactory>::of,
            )?,
        );
        Ok(ServiceObject::value(
            class,
            &[CLIENT_INTERFACE],
            Arc::new(client) as Arc<dyn OidcClientInterface>,
        ))
    });
    // `new OidcEndedSessions($cache, $namespace, $lifetime)`.
    add(registry, ENDED_SESSIONS, |arguments| {
        let class = ENDED_SESSIONS;
        let pool = required(
            arguments,
            class,
            0,
            "cache",
            "Psr\\Cache\\CacheItemPoolInterface",
            pool_of,
        )?;
        Ok(ServiceObject::value(
            class,
            &[],
            Arc::new(OidcEndedSessions::new(
                SharedAdapter(pool),
                string(arguments, 1, "namespace").unwrap_or_default(),
                int(arguments, 2, "lifetime", 0),
            )),
        ))
    });
    // `new OidcTokenRefresher($client, $discovery, $idToken, $clientId,
    // $signatureVerifier, $leeway, $clock, $firewallName)`.
    add(registry, TOKEN_REFRESHER, |arguments| {
        let class = TOKEN_REFRESHER;
        let refresher = OidcTokenRefresher::new(
            required(
                arguments,
                class,
                0,
                "client",
                CLIENT_INTERFACE,
                ServiceObject::<dyn OidcClientInterface>::of,
            )?,
            required(
                arguments,
                class,
                1,
                "discovery",
                DISCOVERY,
                ServiceObject::<OidcDiscovery>::of,
            )?,
            required(
                arguments,
                class,
                2,
                "idToken",
                ID_TOKEN,
                ServiceObject::<OidcIdToken>::of,
            )?,
            string(arguments, 3, "clientId").unwrap_or_default(),
        )
        .with_signature_verifier(optional(
            arguments,
            class,
            4,
            "signatureVerifier",
            SIGNATURE_VERIFIER,
            ServiceObject::<OidcSignatureVerifier>::of,
        )?)
        .with_leeway(int(arguments, 5, "leeway", 30))
        .with_clock(clock(arguments, class, 6, "clock")?)
        .with_firewall_name(string(arguments, 7, "firewallName").as_deref());
        Ok(ServiceObject::value(class, &[], Arc::new(refresher)))
    });
}

/// What a firewall uses.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
fn register_firewall_classes(registry: &mut ClassRegistry) {
    // `new OidcLoginAuthenticator($httpUtils, $userProvider, $oidcClient,
    // $discovery, $idToken, $clientId, $successHandler, $failureHandler,
    // $options, $authorizationParams, $signatureVerifier, $clock,
    // $eventDispatcher, $dpopProofFactory)`.
    add(registry, oidc_login_authenticator::CLASS, |arguments| {
        let class = oidc_login_authenticator::CLASS;
        let login = OidcLoginAuthenticator::new(OidcLoginAuthenticatorArguments {
            http_utils: http_utils(arguments, class, 0)?,
            user_provider: required(
                arguments,
                class,
                1,
                "userProvider",
                USER_PROVIDER_INTERFACES[0],
                user_provider_of,
            )?,
            oidc_client: required(
                arguments,
                class,
                2,
                "oidcClient",
                CLIENT_INTERFACE,
                ServiceObject::<dyn OidcClientInterface>::of,
            )?,
            discovery: required(
                arguments,
                class,
                3,
                "discovery",
                DISCOVERY,
                ServiceObject::<OidcDiscovery>::of,
            )?,
            id_token: required(
                arguments,
                class,
                4,
                "idToken",
                ID_TOKEN,
                ServiceObject::<OidcIdToken>::of,
            )?,
            client_id: string(arguments, 5, "clientId").unwrap_or_default(),
            success_handler: required(
                arguments,
                class,
                6,
                "successHandler",
                SUCCESS_HANDLER_INTERFACE,
                success_handler_of,
            )?,
            failure_handler: required(
                arguments,
                class,
                7,
                "failureHandler",
                FAILURE_HANDLER_INTERFACE,
                failure_handler_of,
            )?,
            options: array(arguments, 8, "options"),
            authorization_params: array(arguments, 9, "authorizationParams")
                .iter()
                .map(|(key, value)| {
                    (
                        String::from_utf8_lossy(&key.bytes()).into_owned(),
                        value
                            .to_php_string()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                    )
                })
                .collect(),
            signature_verifier: optional(
                arguments,
                class,
                10,
                "signatureVerifier",
                SIGNATURE_VERIFIER,
                ServiceObject::<OidcSignatureVerifier>::of,
            )?,
            clock: clock(arguments, class, 11, "clock")?,
            event_dispatcher: optional(
                arguments,
                class,
                12,
                "eventDispatcher",
                "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface",
                full_dispatcher_of,
            )?,
            dpop_proof_factory: optional(
                arguments,
                class,
                13,
                "dpopProofFactory",
                DPOP_PROOF_FACTORY,
                ServiceObject::<DpopProofFactory>::of,
            )?,
        })
        .map_err(container_error)?;
        Ok(authenticator(&arc(login)))
    });
    // `new OidcTokenRefreshListener($tokenStorage, $refresher, $logger)`.
    add(registry, OIDC_TOKEN_REFRESH_LISTENER, |arguments| {
        let class = OIDC_TOKEN_REFRESH_LISTENER;
        let refresher = required(
            arguments,
            class,
            1,
            "refresher",
            TOKEN_REFRESHER,
            ServiceObject::<OidcTokenRefresher>::of,
        )?;
        Ok(listener(
            class,
            Arc::new(OidcTokenRefreshListener::new(
                token_storage_argument(arguments, class, 0)?,
                refresher,
                logger(&argument(arguments, 2, "logger")),
            )),
        ))
    });
    // `new OidcBackChannelLogout($signatureVerifier, $logoutToken,
    // $discovery, $clientId, $endedSessions, $logger)`.
    add(registry, BACK_CHANNEL_LOGOUT, |arguments| {
        let class = BACK_CHANNEL_LOGOUT;
        let verifier = required(
            arguments,
            class,
            0,
            "signatureVerifier",
            SIGNATURE_VERIFIER,
            ServiceObject::<OidcSignatureVerifier>::of,
        )?;
        let token = required(
            arguments,
            class,
            1,
            "logoutToken",
            LOGOUT_TOKEN,
            ServiceObject::<LogoutTokenService>::of,
        )?;
        let ended = required(
            arguments,
            class,
            4,
            "endedSessions",
            ENDED_SESSIONS,
            ServiceObject::<OidcEndedSessions>::of,
        )?;
        Ok(ServiceObject::value(
            class,
            &[],
            Arc::new(OidcBackChannelLogout::new(
                verifier,
                OidcLogoutToken::new(Arc::clone(&token.clock), token.drift),
                required(
                    arguments,
                    class,
                    2,
                    "discovery",
                    DISCOVERY,
                    ServiceObject::<OidcDiscovery>::of,
                )?,
                string(arguments, 3, "clientId").unwrap_or_default(),
                ended,
                logger(&argument(arguments, 5, "logger")),
            )),
        ))
    });
    // `new OidcBackChannelLogoutListener($endedSessions, $firewallName)`.
    add(
        registry,
        oidc_back_channel_logout_listener::CLASS,
        |arguments| {
            let class = oidc_back_channel_logout_listener::CLASS;
            let ended = required(
                arguments,
                class,
                0,
                "endedSessions",
                ENDED_SESSIONS,
                ServiceObject::<OidcEndedSessions>::of,
            )?;
            Ok(
                CallableObject::new(Arc::new(OidcBackChannelLogoutListener::new(
                    ended,
                    string(arguments, 1, "firewallName").unwrap_or_default(),
                )))
                .into_value(),
            )
        },
    );
    // `new OidcEndSessionListener($discovery, $httpUtils,
    // $postLogoutRedirectPath, $logger, $firewallName)`.
    add(registry, oidc_end_session_listener::CLASS, |arguments| {
        let class = oidc_end_session_listener::CLASS;
        Ok(subscriber(
            Arc::new(OidcEndSessionListener::new(
                required(
                    arguments,
                    class,
                    0,
                    "discovery",
                    DISCOVERY,
                    ServiceObject::<OidcDiscovery>::of,
                )?,
                http_utils(arguments, class, 1)?,
                string(arguments, 2, "postLogoutRedirectPath").as_deref(),
                logger(&argument(arguments, 3, "logger")),
                string(arguments, 4, "firewallName").as_deref(),
            )),
            &[],
        ))
    });
}
