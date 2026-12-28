//! The run-time constructors of the `oidc` token handler's services in
//! `security_authenticator_access_token.php` (feature `oidc`;
//! web-token/jwt-library is a dev requirement of upstream's bundle): the
//! signature and encryption algorithms, the `AlgorithmManagerFactory`
//! services and their `create()` factory, `JWKSet::createFromJson()` and
//! `JWK::createFromJson()`, and the `OidcTokenHandler` with its
//! `enableJweSupport()` and `enableDiscovery()` method calls.
//!
//! Upstream: none

use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Key, Value};
use symfony_cache::ProxyAdapter;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::dependency_injection::services::HttpClientObject;
use symfony_http_kernel::services::{add_static, argument};
use symfony_security_core::Error as SecurityError;
use symfony_security_http::access_token::AccessTokenHandlerInterface;
use symfony_security_http::access_token::oidc::jose::{
    Algorithm, AlgorithmManager, Es256, Es384, Es512, Jwk, JwkSet, Ps256, Ps384, Ps512, Rs256,
    Rs384, Rs512,
};
use symfony_security_http::access_token::oidc::jwe::{
    A128CbcHs256, A128Gcm, A192CbcHs384, A192Gcm, A256CbcHs512, A256Gcm, EcdhEs, EcdhSs, RsaOaep,
};
use symfony_security_http::access_token::oidc::oidc_token_handler::DiscoveryCache;
use symfony_security_http::access_token::oidc::{OidcTokenHandler, OidcTokenHandlerOptions};
use symfony_security_http::authenticator::passport::badge::UserBadge;

use super::access_token::HANDLER_INTERFACE;
use super::object::{Method, ServiceObject};
use super::{add, iterable, logger, optional, required, string, thrown, type_error};

const ALGORITHM: &str = "Jose\\Component\\Core\\Algorithm";
const ALGORITHM_INTERFACES: &[&str] = &[ALGORITHM];
pub(super) const ALGORITHM_MANAGER: &str = "Jose\\Component\\Core\\AlgorithmManager";
const ALGORITHM_MANAGER_FACTORY: &str = "Jose\\Component\\Core\\AlgorithmManagerFactory";
pub(super) const JWK_SET: &str = "Jose\\Component\\Core\\JWKSet";
pub(super) const JWK_CLASS: &str = "Jose\\Component\\Core\\JWK";
const OIDC_TOKEN_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenHandler";
const OIDC_TOKEN_HANDLER_INTERFACES: &[&str] = &[HANDLER_INTERFACE];
const CLOCK_INTERFACE: &str = "Psr\\Clock\\ClockInterface";
pub(super) const CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\CacheInterface";
pub(super) const HTTP_CLIENT_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\HttpClientInterface";

/// A security error as the container's error.
pub(super) fn container_error(e: SecurityError) -> Error {
    Error::new(ErrorKind::Other(e.class.name()), e.message)
}

/// An algorithm class and how to make its object.
type AlgorithmClass = (&'static str, fn() -> Algorithm);

/// The algorithm classes of the bundle's services, and how to make each.
fn algorithms() -> Vec<AlgorithmClass> {
    vec![
        ("Jose\\Component\\Signature\\Algorithm\\ES256", || {
            Algorithm::Signature(Arc::new(Es256))
        }),
        ("Jose\\Component\\Signature\\Algorithm\\ES384", || {
            Algorithm::Signature(Arc::new(Es384))
        }),
        ("Jose\\Component\\Signature\\Algorithm\\ES512", || {
            Algorithm::Signature(Arc::new(Es512))
        }),
        ("Jose\\Component\\Signature\\Algorithm\\RS256", || {
            Algorithm::Signature(Arc::new(Rs256))
        }),
        ("Jose\\Component\\Signature\\Algorithm\\RS384", || {
            Algorithm::Signature(Arc::new(Rs384))
        }),
        ("Jose\\Component\\Signature\\Algorithm\\RS512", || {
            Algorithm::Signature(Arc::new(Rs512))
        }),
        ("Jose\\Component\\Signature\\Algorithm\\PS256", || {
            Algorithm::Signature(Arc::new(Ps256))
        }),
        ("Jose\\Component\\Signature\\Algorithm\\PS384", || {
            Algorithm::Signature(Arc::new(Ps384))
        }),
        ("Jose\\Component\\Signature\\Algorithm\\PS512", || {
            Algorithm::Signature(Arc::new(Ps512))
        }),
        (
            "Jose\\Component\\Encryption\\Algorithm\\KeyEncryption\\RSAOAEP",
            || Algorithm::KeyEncryption(Arc::new(RsaOaep)),
        ),
        (
            "Jose\\Component\\Encryption\\Algorithm\\KeyEncryption\\ECDHES",
            || Algorithm::KeyEncryption(Arc::new(EcdhEs)),
        ),
        (
            "Jose\\Component\\Encryption\\Algorithm\\KeyEncryption\\ECDHSS",
            || Algorithm::KeyEncryption(Arc::new(EcdhSs)),
        ),
        (
            "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A128CBCHS256",
            || Algorithm::ContentEncryption(Arc::new(A128CbcHs256)),
        ),
        (
            "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A192CBCHS384",
            || Algorithm::ContentEncryption(Arc::new(A192CbcHs384)),
        ),
        (
            "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A256CBCHS512",
            || Algorithm::ContentEncryption(Arc::new(A256CbcHs512)),
        ),
        (
            "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A128GCM",
            || Algorithm::ContentEncryption(Arc::new(A128Gcm)),
        ),
        (
            "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A192GCM",
            || Algorithm::ContentEncryption(Arc::new(A192Gcm)),
        ),
        (
            "Jose\\Component\\Encryption\\Algorithm\\ContentEncryption\\A256GCM",
            || Algorithm::ContentEncryption(Arc::new(A256Gcm)),
        ),
    ]
}

/// The algorithm a value holds.
fn algorithm_of(value: &Value) -> Option<Arc<Algorithm>> {
    ServiceObject::<Algorithm>::of(value)
}

/// An `AlgorithmManager` service.
fn manager_value(manager: AlgorithmManager) -> Value {
    ServiceObject::value(ALGORITHM_MANAGER, &[], Arc::new(manager))
}

/// The algorithm manager a value holds.
pub(super) fn manager_of(value: &Value) -> Option<Arc<AlgorithmManager>> {
    ServiceObject::<AlgorithmManager>::of(value)
}

/// The key set a value holds.
pub(super) fn jwk_set_of(value: &Value) -> Option<Arc<JwkSet>> {
    ServiceObject::<JwkSet>::of(value)
}

/// The key a value holds.
pub(super) fn jwk_of(value: &Value) -> Option<Arc<Jwk>> {
    ServiceObject::<Jwk>::of(value)
}

/// `AlgorithmManagerFactory`: the algorithms by alias.
type Factory = Vec<(String, Algorithm)>;

const FACTORY_METHODS: &[Method<Factory>] = &[("create", create)];

/// `AlgorithmManagerFactory::create($aliases)`.
fn create(factory: &Factory, arguments: &[Value]) -> std::result::Result<Value, Thrown> {
    let invalid =
        |message: String| thrown(&SecurityError::php("InvalidArgumentException", message));
    let aliases = match arguments.first() {
        Some(Value::Array(aliases)) => aliases.clone(),
        other => {
            return Err(thrown(&SecurityError::php(
                "TypeError",
                format!(
                    "Jose\\Component\\Core\\AlgorithmManagerFactory::create(): Argument #1 ($aliases) must be of type array, {} given",
                    other.map_or_else(|| "null".to_owned(), Value::debug_type)
                ),
            )));
        }
    };
    let mut selected = Vec::new();
    for (_, alias) in aliases.iter() {
        let Value::String(alias) = alias else {
            return Err(invalid("Invalid algorithm alias.".to_owned()));
        };
        let alias = alias.to_string_lossy();
        let Some((_, algorithm)) = factory.iter().find(|(name, _)| *name == alias) else {
            return Err(invalid(format!(
                "The algorithm with the alias \"{alias}\" is not supported."
            )));
        };
        selected.push(algorithm.clone());
    }
    Ok(manager_value(AlgorithmManager::from_algorithms(selected)))
}

/// The `OidcTokenHandler` service: `enableJweSupport()` changes it after
/// its construction, as the container's method call does.
struct OidcHandlerService(RwLock<OidcTokenHandler>);

impl AccessTokenHandlerInterface for OidcHandlerService {
    fn get_user_badge_from(
        &self,
        access_token: &str,
    ) -> std::result::Result<UserBadge, SecurityError> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get_user_badge_from(access_token)
    }
}

const HANDLER_SERVICE_METHODS: &[Method<OidcHandlerService>] = &[
    ("enableJweSupport", enable_jwe_support),
    ("enableDiscovery", enable_discovery),
    ("reset", |handler, _| {
        handler
            .0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .reset();
        Ok(Value::Null)
    }),
];

/// `enableDiscovery($cache, $client, $oidcConfigurationCacheKey,
/// $enforceKeyUsageVerification = true)`: one client, or a list of them.
/// A client by a base URI keeps it as its key, as the array PHP gets.
fn enable_discovery(
    handler: &OidcHandlerService,
    arguments: &[Value],
) -> std::result::Result<Value, Thrown> {
    let method = Call {
        class: OIDC_TOKEN_HANDLER,
        method: "enableDiscovery",
        arguments,
    };
    let cache = method.required(0, "cache", CACHE_INTERFACE, discovery_cache_of)?;
    let clients = match arguments.get(1) {
        Some(Value::Array(clients)) => clients
            .iter()
            .map(|(key, client)| {
                let issuer = match key {
                    Key::Int(_) => None,
                    Key::Str(issuer) => Some(issuer.to_string_lossy().into_owned()),
                };
                http_client_of(client)
                    .map(|client| (issuer, client))
                    .ok_or_else(|| method.type_error(1, "client", HTTP_CLIENT_INTERFACE))
            })
            .collect::<std::result::Result<Vec<_>, Thrown>>()?,
        _ => vec![(
            None,
            method.required(1, "client", HTTP_CLIENT_INTERFACE, http_client_of)?,
        )],
    };
    handler
        .0
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .enable_discovery(
            &cache,
            clients,
            &method.string(2),
            arguments.get(3).is_none_or(Value::is_truthy),
        );
    Ok(Value::Null)
}

/// A call of a service's method: what its argument errors name.
pub(super) struct Call<'a> {
    pub(super) class: &'static str,
    pub(super) method: &'static str,
    pub(super) arguments: &'a [Value],
}

impl Call<'_> {
    /// The `TypeError` for the argument at `position`.
    pub(super) fn type_error(&self, position: usize, name: &str, type_name: &str) -> Thrown {
        thrown(&SecurityError::php(
            "TypeError",
            format!(
                "{}::{}(): Argument #{} (${name}) must be of type {type_name}, {} given",
                self.class,
                self.method,
                position + 1,
                self.arguments
                    .get(position)
                    .map_or_else(|| "null".to_owned(), Value::debug_type)
            ),
        ))
    }

    /// The argument that `of` reads.
    pub(super) fn required<T: ?Sized>(
        &self,
        position: usize,
        name: &str,
        type_name: &str,
        of: impl Fn(&Value) -> Option<Arc<T>>,
    ) -> std::result::Result<Arc<T>, Thrown> {
        self.arguments
            .get(position)
            .and_then(of)
            .ok_or_else(|| self.type_error(position, name, type_name))
    }

    /// A string argument.
    pub(super) fn string(&self, position: usize) -> String {
        self.arguments
            .get(position)
            .and_then(Value::to_php_string)
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

/// The HTTP client a value holds.
pub(super) fn http_client_of(value: &Value) -> Option<Arc<dyn HttpClientInterface>> {
    HttpClientObject::of(value).map(|client| Arc::new(client) as Arc<dyn HttpClientInterface>)
}

/// The cache pool a value holds, as the `CacheInterface` of a discovery.
pub(super) fn discovery_cache_of(value: &Value) -> Option<Arc<dyn DiscoveryCache>> {
    let pool = pool_of(value)?;
    ProxyAdapter::new(pool, b"", 0)
        .ok()
        .map(|cache| Arc::new(cache) as Arc<dyn DiscoveryCache>)
}

/// `enableJweSupport($decryptionKeyset, $decryptionAlgorithms,
/// $enforceEncryption)`.
fn enable_jwe_support(
    handler: &OidcHandlerService,
    arguments: &[Value],
) -> std::result::Result<Value, Thrown> {
    let type_error = |position: usize, name: &str, type_name: &str| {
        thrown(&SecurityError::php(
            "TypeError",
            format!(
                "{OIDC_TOKEN_HANDLER}::enableJweSupport(): Argument #{} (${name}) must be of type {type_name}, {} given",
                position + 1,
                arguments
                    .get(position)
                    .map_or_else(|| "null".to_owned(), Value::debug_type)
            ),
        ))
    };
    let keyset = arguments
        .first()
        .and_then(jwk_set_of)
        .ok_or_else(|| type_error(0, "decryptionKeyset", JWK_SET))?;
    let algorithms = arguments
        .get(1)
        .and_then(manager_of)
        .ok_or_else(|| type_error(1, "decryptionAlgorithms", ALGORITHM_MANAGER))?;
    let enforce = arguments.get(2).is_some_and(Value::is_truthy);
    handler
        .0
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .enable_jwe_support((*keyset).clone(), (*algorithms).clone(), enforce);
    Ok(Value::Null)
}

/// The access token handler a value holds, when it is the OIDC one.
pub fn handler_of(value: &Value) -> Option<Arc<dyn AccessTokenHandlerInterface>> {
    ServiceObject::<OidcHandlerService>::of(value)
        .map(|handler| handler as Arc<dyn AccessTokenHandlerInterface>)
}

/// Registers the constructors and the static factories.
#[expect(
    clippy::too_many_lines,
    reason = "one table of the services and their constructor arguments"
)]
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    // what `ContainerBuilder::willBeAvailable('web-token/jwt-library',
    // Algorithm::class)` looks for
    registry.add_class(ClassMetadata::interface(ALGORITHM));
    for (class, make) in algorithms() {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_interfaces(ALGORITHM_INTERFACES);
        registry.add_class(metadata);
        add(registry, class, move |_| {
            Ok(ServiceObject::value(
                class,
                ALGORITHM_INTERFACES,
                Arc::new(make()),
            ))
        });
    }
    let factory = registry.class(ALGORITHM_MANAGER_FACTORY).map_or_else(
        || ClassMetadata::class(ALGORITHM_MANAGER_FACTORY),
        |class| (*class).clone(),
    );
    if factory.declared_method("create").is_none() {
        registry.add_class(
            factory
                .with_method(MethodMetadata::public("create").with_return_type(ALGORITHM_MANAGER)),
        );
    }
    // `new AlgorithmManagerFactory($algorithms)`: by `name()`.
    add(registry, ALGORITHM_MANAGER_FACTORY, |arguments| {
        let mut factory: Factory = Vec::new();
        for value in iterable(arguments, ALGORITHM_MANAGER_FACTORY, 0, "algorithms")?.values()? {
            let algorithm = algorithm_of(&value).ok_or_else(|| {
                type_error(
                    ALGORITHM_MANAGER_FACTORY,
                    0,
                    "algorithms",
                    ALGORITHM,
                    &value,
                )
            })?;
            let name = algorithm.name().to_owned();
            if let Some(slot) = factory.iter_mut().find(|(alias, _)| *alias == name) {
                slot.1 = (*algorithm).clone();
            } else {
                factory.push((name, (*algorithm).clone()));
            }
        }
        Ok(ServiceObject::with_methods(
            ALGORITHM_MANAGER_FACTORY,
            &[],
            Arc::new(factory),
            FACTORY_METHODS,
        ))
    });
    add_static(registry, JWK_SET, "createFromJson", |arguments| {
        let json = string(arguments, 0, "json").unwrap_or_default();
        let keyset = JwkSet::create_from_json(json.as_bytes()).map_err(container_error)?;
        Ok(ServiceObject::value(JWK_SET, &[], Arc::new(keyset)))
    });
    add_static(registry, JWK_CLASS, "createFromJson", |arguments| {
        let json = string(arguments, 0, "json").unwrap_or_default();
        let data =
            php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false)
                .map_err(|e| {
                    Error::new(ErrorKind::Other("JsonException".to_owned()), e.to_string())
                })?;
        let Value::Array(data) = data else {
            return Err(Error::new(
                ErrorKind::Other("InvalidArgumentException".to_owned()),
                "Invalid argument.",
            ));
        };
        let jwk = Jwk::new(data).map_err(container_error)?;
        Ok(ServiceObject::value(JWK_CLASS, &[], Arc::new(jwk)))
    });
    // `new OidcTokenHandler($signatureAlgorithm, $signatureKeyset,
    // $audience, $issuers, $claim, $logger, $clock, $allowedTimeDrift,
    // $enforceAtJwtType)`.
    add(registry, OIDC_TOKEN_HANDLER, |arguments| {
        let class = OIDC_TOKEN_HANDLER;
        let signature = required(
            arguments,
            class,
            0,
            "signatureAlgorithm",
            ALGORITHM_MANAGER,
            manager_of,
        )?;
        let keyset = optional(arguments, class, 1, "signatureKeyset", JWK_SET, jwk_set_of)?;
        let issuers = match argument(arguments, 3, "issuers") {
            Value::Array(issuers) => issuers
                .iter()
                .filter_map(|(_, issuer)| issuer.to_php_string())
                .map(|issuer| issuer.to_string_lossy().into_owned())
                .collect(),
            other => return Err(type_error(class, 3, "issuers", "array", &other)),
        };
        let clock = optional(arguments, class, 6, "clock", CLOCK_INTERFACE, |value| {
            symfony_clock::object::clock_of(value)
                .map(|clock| clock as Arc<dyn symfony_clock::PsrClockInterface>)
        })?;
        let audiences = match argument(arguments, 2, "audience") {
            Value::Array(audiences) => audiences
                .iter()
                .map(|(_, audience)| audience.to_php_string().unwrap_or_default())
                .map(|audience| audience.to_string_lossy().into_owned())
                .collect(),
            _ => vec![string(arguments, 2, "audience").unwrap_or_default()],
        };
        let enforce_at_jwt_type = argument(arguments, 8, "enforceAtJwtType");
        let handler = OidcTokenHandler::new(
            (*signature).clone(),
            keyset.map(|keyset| (*keyset).clone()),
            audiences,
            issuers,
            OidcTokenHandlerOptions {
                claim: string(arguments, 4, "claim").unwrap_or_else(|| "sub".to_owned()),
                logger: logger(&argument(arguments, 5, "logger")),
                clock,
                allowed_time_drift: php2rs_compatibility_tools::value::ops::to_int(&argument(
                    arguments,
                    7,
                    "allowedTimeDrift",
                )),
                enforce_at_jwt_type: (!enforce_at_jwt_type.is_null())
                    .then(|| enforce_at_jwt_type.is_truthy()),
            },
        )
        .map_err(container_error)?;
        Ok(ServiceObject::with_methods(
            class,
            OIDC_TOKEN_HANDLER_INTERFACES,
            Arc::new(OidcHandlerService(RwLock::new(handler))),
            HANDLER_SERVICE_METHODS,
        ))
    });
}
