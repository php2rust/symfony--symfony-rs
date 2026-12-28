//! The run-time constructors of the services of
//! `security_authenticator_access_token.php` that read tokens with an
//! authorization server or check them (feature `oidc`): the
//! `OidcUserInfoTokenHandler` and the `Oauth2TokenHandler` with their
//! method calls, the `OidcTokenGenerator` and the `DpopSenderConstraint`.
//!
//! Upstream: none

use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_cache::adapter::SharedAdapter;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_http_kernel::services::argument;
use symfony_security_core::Error as SecurityError;
use symfony_security_http::access_token::AccessTokenHandlerInterface;
use symfony_security_http::access_token::dpop::DpopSenderConstraint;
use symfony_security_http::access_token::oauth2::{Oauth2TokenHandler, Oauth2TokenHandlerOptions};
use symfony_security_http::access_token::oidc::{OidcTokenGenerator, OidcUserInfoTokenHandler};
use symfony_security_http::authenticator::passport::badge::UserBadge;

use super::access_token::HANDLER_INTERFACE;
use super::authorization::sender_constraint_value;
use super::object::{Method, ServiceObject};
use super::oidc::{
    ALGORITHM_MANAGER, CACHE_INTERFACE, Call, HTTP_CLIENT_INTERFACE, JWK_SET, container_error,
    discovery_cache_of, http_client_of, jwk_set_of, manager_of,
};
use super::{add, clock, int, logger, required, string, thrown};

const OIDC_USER_INFO_TOKEN_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcUserInfoTokenHandler";
const OAUTH2_TOKEN_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\OAuth2\\Oauth2TokenHandler";
const OIDC_TOKEN_GENERATOR: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenGenerator";
const DPOP_SENDER_CONSTRAINT: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\Dpop\\DpopSenderConstraint";
const HANDLER_INTERFACES: &[&str] = &[HANDLER_INTERFACE];

/// A handler that a container's method calls change after its
/// construction.
struct Handler<H>(RwLock<H>);

impl<H> Handler<H> {
    fn new(handler: H) -> Arc<Self> {
        Arc::new(Self(RwLock::new(handler)))
    }

    fn read<T>(&self, read: impl FnOnce(&H) -> T) -> T {
        read(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn change<T>(&self, change: impl FnOnce(&mut H) -> T) -> T {
        change(&mut self.0.write().unwrap_or_else(PoisonError::into_inner))
    }
}

impl<H: AccessTokenHandlerInterface> AccessTokenHandlerInterface for Handler<H> {
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, SecurityError> {
        self.read(|handler| handler.get_user_badge_from(access_token))
    }
}

/// The access token handler a value holds, when it is one of this file.
pub(super) fn handler_of(value: &Value) -> Option<Arc<dyn AccessTokenHandlerInterface>> {
    ServiceObject::<Handler<OidcUserInfoTokenHandler>>::of(value)
        .map(|handler| handler as Arc<dyn AccessTokenHandlerInterface>)
        .or_else(|| {
            ServiceObject::<Handler<Oauth2TokenHandler>>::of(value)
                .map(|handler| handler as Arc<dyn AccessTokenHandlerInterface>)
        })
}

const USER_INFO_METHODS: &[Method<Handler<OidcUserInfoTokenHandler>>] = &[
    // `enableDiscovery($cache, $oidcConfigurationCacheKey)`.
    ("enableDiscovery", |handler, arguments| {
        let call = Call {
            class: OIDC_USER_INFO_TOKEN_HANDLER,
            method: "enableDiscovery",
            arguments,
        };
        let cache = call.required(0, "cache", CACHE_INTERFACE, discovery_cache_of)?;
        handler.change(|handler| handler.enable_discovery(cache, &call.string(1)));
        Ok(Value::Null)
    }),
    ("reset", |handler, _| {
        handler.read(OidcUserInfoTokenHandler::reset);
        Ok(Value::Null)
    }),
];

const OAUTH2_METHODS: &[Method<Handler<Oauth2TokenHandler>>] = &[
    ("enableCache", enable_cache),
    ("enableSignedResponse", enable_signed_response),
    (
        "enableSignedResponseDiscovery",
        enable_signed_response_discovery,
    ),
    ("reset", |handler, _| {
        handler.read(Oauth2TokenHandler::reset);
        Ok(Value::Null)
    }),
];

/// `enableCache($cache, $cacheKeyPrefix, $ttl = 60)`.
fn enable_cache(
    handler: &Handler<Oauth2TokenHandler>,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let call = Call {
        class: OAUTH2_TOKEN_HANDLER,
        method: "enableCache",
        arguments,
    };
    let cache = call.required(0, "cache", CACHE_INTERFACE, discovery_cache_of)?;
    let ttl = arguments
        .get(2)
        .map_or(60, php2rs_compatibility_tools::value::ops::to_int);
    handler
        .change(|handler| handler.enable_cache(cache, &call.string(1), ttl))
        .map(|()| Value::Null)
        .map_err(|e| thrown(&e))
}

/// `enableSignedResponse($algorithms, $keyset, $enforce = true)`.
fn enable_signed_response(
    handler: &Handler<Oauth2TokenHandler>,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let call = Call {
        class: OAUTH2_TOKEN_HANDLER,
        method: "enableSignedResponse",
        arguments,
    };
    let algorithms = call.required(0, "algorithms", ALGORITHM_MANAGER, manager_of)?;
    let keyset = match arguments.get(1) {
        None | Some(Value::Null) => None,
        Some(_) => {
            let keyset = call.required(1, "keyset", &format!("?{JWK_SET}"), jwk_set_of)?;
            Some((*keyset).clone())
        }
    };
    let enforce = arguments.get(2).is_none_or(Value::is_truthy);
    handler.change(|handler| {
        handler.enable_signed_response((*algorithms).clone(), keyset, enforce);
    });
    Ok(Value::Null)
}

/// `enableSignedResponseDiscovery($cache, $client, $cacheKey)`.
fn enable_signed_response_discovery(
    handler: &Handler<Oauth2TokenHandler>,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let call = Call {
        class: OAUTH2_TOKEN_HANDLER,
        method: "enableSignedResponseDiscovery",
        arguments,
    };
    let cache = call.required(0, "cache", CACHE_INTERFACE, discovery_cache_of)?;
    let client = call.required(1, "client", HTTP_CLIENT_INTERFACE, http_client_of)?;
    handler
        .change(|handler| handler.enable_signed_response_discovery(cache, client, &call.string(2)))
        .map(|()| Value::Null)
        .map_err(|e| thrown(&e))
}

/// A `string|array` argument as a list.
fn list(arguments: &PhpArray, position: i64, name: &str) -> Vec<String> {
    match argument(arguments, position, name) {
        Value::Null => Vec::new(),
        Value::Array(values) => values
            .values()
            .filter_map(Value::to_php_string)
            .map(|value| value.to_string_lossy().into_owned())
            .collect(),
        value => value
            .to_php_string()
            .map(|value| value.to_string_lossy().into_owned())
            .into_iter()
            .collect(),
    }
}

/// Declares to `registry` the constructors of these services.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    // `new OidcUserInfoTokenHandler($client, $logger, $claim)`.
    add(registry, OIDC_USER_INFO_TOKEN_HANDLER, |arguments| {
        let class = OIDC_USER_INFO_TOKEN_HANDLER;
        let client = required(
            arguments,
            class,
            0,
            "client",
            HTTP_CLIENT_INTERFACE,
            http_client_of,
        )?;
        let handler = OidcUserInfoTokenHandler::new(
            client,
            logger(&argument(arguments, 1, "logger")),
            &string(arguments, 2, "claim").unwrap_or_else(|| "sub".to_owned()),
        );
        Ok(ServiceObject::with_methods(
            class,
            HANDLER_INTERFACES,
            Handler::new(handler),
            USER_INFO_METHODS,
        ))
    });
    // `new Oauth2TokenHandler($client, $logger, $audiences, $issuer,
    // $claim, $clock, $allowedTimeDrift)`.
    add(registry, OAUTH2_TOKEN_HANDLER, |arguments| {
        let class = OAUTH2_TOKEN_HANDLER;
        let client = required(
            arguments,
            class,
            0,
            "client",
            HTTP_CLIENT_INTERFACE,
            http_client_of,
        )?;
        let handler = Oauth2TokenHandler::new(
            client,
            Oauth2TokenHandlerOptions {
                logger: logger(&argument(arguments, 1, "logger")),
                audiences: list(arguments, 2, "audiences"),
                issuer: string(arguments, 3, "issuer"),
                claim: string(arguments, 4, "claim"),
                clock: clock(arguments, class, 5, "clock")?,
                allowed_time_drift: int(arguments, 6, "allowedTimeDrift", 0),
            },
        )
        .map_err(container_error)?;
        Ok(ServiceObject::with_methods(
            class,
            HANDLER_INTERFACES,
            Handler::new(handler),
            OAUTH2_METHODS,
        ))
    });
    // `new OidcTokenGenerator($algorithmManager, $jwkset, $audience,
    // $issuers, $claim, $clock)`.
    add(registry, OIDC_TOKEN_GENERATOR, |arguments| {
        let class = OIDC_TOKEN_GENERATOR;
        let algorithms = required(
            arguments,
            class,
            0,
            "algorithmManager",
            ALGORITHM_MANAGER,
            manager_of,
        )?;
        let keyset = required(arguments, class, 1, "jwkset", JWK_SET, jwk_set_of)?;
        let generator = OidcTokenGenerator::new(
            (*algorithms).clone(),
            (*keyset).clone(),
            list(arguments, 2, "audience"),
            list(arguments, 3, "issuers"),
            &string(arguments, 4, "claim").unwrap_or_else(|| "sub".to_owned()),
            clock(arguments, class, 5, "clock")?,
        )
        .map_err(container_error)?;
        Ok(ServiceObject::value(class, &[], Arc::new(generator)))
    });
    // `new DpopSenderConstraint($algorithms, $proofReplayCache, $clock,
    // $proofLifetime, $allowedTimeDrift, $logger)`.
    add(registry, DPOP_SENDER_CONSTRAINT, |arguments| {
        let class = DPOP_SENDER_CONSTRAINT;
        let algorithms = required(
            arguments,
            class,
            0,
            "algorithms",
            ALGORITHM_MANAGER,
            manager_of,
        )?;
        let pool = required(
            arguments,
            class,
            1,
            "proofReplayCache",
            "Psr\\Cache\\CacheItemPoolInterface",
            pool_of,
        )?;
        let constraint = DpopSenderConstraint::new(
            (*algorithms).clone(),
            SharedAdapter(pool),
            clock(arguments, class, 2, "clock")?,
            int(arguments, 3, "proofLifetime", 60),
            int(arguments, 4, "allowedTimeDrift", 5),
            logger(&argument(arguments, 5, "logger")),
        )
        .map_err(container_error)?;
        Ok(sender_constraint_value(class, Arc::new(constraint)))
    });
}
