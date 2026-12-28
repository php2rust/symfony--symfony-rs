//! The constructors of the remember-me services
//! (`security_authenticator_remember_me.php` and the services
//! `RememberMeFactory` makes of them): the response listener, the
//! signature hasher, the signature and persistent handlers, the cache
//! token verifier, the firewall-aware handler, the conditions and
//! remember-me listeners and the authenticator.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_cache::adapter::SharedAdapter;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::services::{arc_of, argument};
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_security_core::authentication::remember_me::{
    CacheTokenVerifier, TokenProviderInterface, TokenVerifierInterface,
};
use symfony_security_core::signature::SignatureHasher;
use symfony_security_core::signature::signature_hasher::PropertyAccessorRef;
use symfony_security_http::authentication::authenticator_manager::{
    AuthenticatorInterface, AuthenticatorObject,
};
use symfony_security_http::authenticator::remember_me_authenticator::{
    self, RememberMeAuthenticator,
};
use symfony_security_http::event_listener::{
    CheckRememberMeConditionsListener, RememberMeListener, check_remember_me_conditions_listener,
    remember_me_listener,
};
use symfony_security_http::remember_me::{
    PersistentRememberMeHandler, RememberMeHandlerInterface, RememberMeOptions, ResponseListener,
    SignatureRememberMeHandler, persistent_remember_me_handler, response_listener,
};

use super::login_link::ExpiredSignatureStorageService;
use super::object::ServiceObject;
use super::{add, logger, required, string, subscriber, token_storage_argument, user_provider_of};
use crate::remember_me::firewall_aware_remember_me_handler::remember_me_handler_of;
use crate::remember_me::{DecoratedRememberMeHandler, FirewallAwareRememberMeHandler};
use crate::security::FirewallMap;

/// `SignatureHasher::class`.
const SIGNATURE_HASHER: &str = "Symfony\\Component\\Security\\Core\\Signature\\SignatureHasher";

/// `SignatureRememberMeHandler::class`.
const SIGNATURE_REMEMBER_ME_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\RememberMe\\SignatureRememberMeHandler";

/// `RememberMeHandlerInterface::class`.
const REMEMBER_ME_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\RememberMe\\RememberMeHandlerInterface";

/// `PersistentRememberMeHandler::class`.
const PERSISTENT_REMEMBER_ME_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\RememberMe\\PersistentRememberMeHandler";

/// `CacheTokenVerifier::class`.
const CACHE_TOKEN_VERIFIER: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\RememberMe\\CacheTokenVerifier";

/// `TokenVerifierInterface::class`.
const TOKEN_VERIFIER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\RememberMe\\TokenVerifierInterface";

/// `TokenProviderInterface::class`.
const TOKEN_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\RememberMe\\TokenProviderInterface";

/// The interfaces of a remember-me handler service.
const HANDLER_INTERFACES: &[&str] = &[REMEMBER_ME_HANDLER_INTERFACE];

/// `RequestStack::class`.
const REQUEST_STACK: &str = "Symfony\\Component\\HttpFoundation\\RequestStack";

/// The value of `key` in `options`, when it is set and not `null`.
fn option<'a>(options: &'a PhpArray, key: &str) -> Option<&'a Value> {
    options
        .get(&Key::from(key))
        .filter(|value| !value.is_null())
}

/// A string option.
fn text(options: &PhpArray, key: &str) -> Option<String> {
    option(options, key)
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
}

/// `$options` of a remember-me handler: upstream's defaults merged with
/// the given keys. `secure` is `null` (the request's) for `null` and
/// `auto`.
fn remember_me_options(value: &Value) -> RememberMeOptions {
    let mut options = RememberMeOptions::default();
    let Some(given) = value.as_array() else {
        return options;
    };
    if let Some(name) = text(given, "name") {
        options.name = name;
    }
    if let Some(lifetime) = option(given, "lifetime") {
        options.lifetime = php2rs_compatibility_tools::value::ops::to_int(lifetime);
    }
    if let Some(path) = text(given, "path") {
        options.path = path;
    }
    if given.contains_key(&Key::from("domain")) {
        options.domain = text(given, "domain");
    }
    if given.contains_key(&Key::from("secure")) {
        options.secure = match option(given, "secure") {
            None => None,
            Some(Value::String(s)) if s.as_bytes() == b"auto" => None,
            Some(secure) => Some(secure.is_truthy()),
        };
    }
    if let Some(httponly) = option(given, "httponly") {
        options.httponly = httponly.is_truthy();
    }
    if given.contains_key(&Key::from("samesite")) {
        options.samesite = text(given, "samesite");
    }
    if let Some(always) = option(given, "always_remember_me") {
        options.always_remember_me = always.is_truthy();
    }
    if let Some(parameter) = text(given, "remember_me_parameter") {
        options.remember_me_parameter = parameter;
    }
    options
}

/// A remember-me handler service.
fn handler_value(class: &str, handler: Arc<dyn RememberMeHandlerInterface>) -> Value {
    ServiceObject::value(class, HANDLER_INTERFACES, handler)
}

/// The remember-me handler argument at `position`.
fn handler_argument(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> symfony_dependency_injection::Result<Arc<dyn RememberMeHandlerInterface>> {
    required(
        arguments,
        class,
        position,
        "rememberMeHandler",
        REMEMBER_ME_HANDLER_INTERFACE,
        remember_me_handler_of,
    )
}

/// Declares to `registry` the constructors of the remember-me services.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, response_listener::CLASS, |_| {
        Ok(subscriber(Arc::new(ResponseListener), &[]))
    });
    add(registry, SIGNATURE_HASHER, |arguments| {
        let accessor = required(
            arguments,
            SIGNATURE_HASHER,
            0,
            "propertyAccessor",
            "Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface",
            PropertyAccessorObject::of,
        )?;
        let accessor: PropertyAccessorRef = accessor;
        let properties = argument(arguments, 1, "signatureProperties")
            .as_array()
            .map_or_default(|properties| {
                properties
                    .values()
                    .filter_map(Value::to_php_string)
                    .map(|s| s.to_string_lossy().into_owned())
                    .collect()
            });
        // `#[\SensitiveParameter] string|array $secret`
        let secret = argument(arguments, 2, "secret");
        let secrets: Vec<PhpString> = match &secret {
            Value::Array(secrets) => secrets.values().filter_map(Value::to_php_string).collect(),
            secret => secret.to_php_string().into_iter().collect(),
        };
        let secrets: Vec<&[u8]> = secrets.iter().map(PhpString::as_bytes).collect();
        let storage = super::optional(
            arguments,
            SIGNATURE_HASHER,
            3,
            "expiredSignaturesStorage",
            super::login_link::EXPIRED_SIGNATURE_STORAGE,
            ServiceObject::<ExpiredSignatureStorageService>::of,
        )?;
        let max_uses = argument(arguments, 4, "maxUses");
        let max_uses = (!max_uses.is_null())
            .then(|| php2rs_compatibility_tools::value::ops::to_int(&max_uses));
        let clock = super::clock(arguments, SIGNATURE_HASHER, 5, "clock")?;
        let purpose = string(arguments, 6, "purpose");
        let mut hasher = SignatureHasher::with_secrets(
            accessor,
            properties,
            &secrets,
            storage.map(|storage| storage.storage()),
            max_uses,
        )
        .map_err(|e| super::container_error(&(Arc::new(e) as Throwable)))?
        .for_purpose(&purpose.unwrap_or_default());
        if let Some(clock) = clock {
            hasher = hasher.with_clock(clock);
        }
        Ok(ServiceObject::value(
            SIGNATURE_HASHER,
            &[],
            Arc::new(hasher),
        ))
    });
    add(registry, SIGNATURE_REMEMBER_ME_HANDLER, |arguments| {
        let class = SIGNATURE_REMEMBER_ME_HANDLER;
        let hasher = required(
            arguments,
            class,
            0,
            "signatureHasher",
            SIGNATURE_HASHER,
            ServiceObject::<SignatureHasher>::of,
        )?;
        let provider = required(
            arguments,
            class,
            1,
            "userProvider",
            "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface",
            user_provider_of,
        )?;
        let given = argument(arguments, 2, "requestStack");
        let stack = RequestStackObject::stack(&given)
            .ok_or_else(|| super::type_error(class, 2, "requestStack", REQUEST_STACK, &given))?;
        let options = remember_me_options(&argument(arguments, 3, "options"));
        let mut handler = SignatureRememberMeHandler::new(
            hasher,
            provider,
            stack,
            options,
            logger(&argument(arguments, 4, "logger")),
        );
        if let Some(clock) = super::clock(arguments, class, 5, "clock")? {
            handler = handler.with_clock(clock);
        }
        Ok(handler_value(class, Arc::new(handler)))
    });
    add(registry, CACHE_TOKEN_VERIFIER, |arguments| {
        let pool = required(
            arguments,
            CACHE_TOKEN_VERIFIER,
            0,
            "cache",
            "Psr\\Cache\\CacheItemPoolInterface",
            pool_of,
        )?;
        let ttl = argument(arguments, 1, "outdatedTokenTtl");
        let ttl = if ttl.is_null() {
            60
        } else {
            php2rs_compatibility_tools::value::ops::to_int(&ttl)
        };
        let prefix = string(arguments, 2, "cacheKeyPrefix")
            .unwrap_or_else(|| "rememberme-stale-".to_owned());
        let verifier: Arc<dyn TokenVerifierInterface> = Arc::new(CacheTokenVerifier::with_options(
            SharedAdapter(pool),
            ttl,
            &prefix,
        ));
        Ok(ServiceObject::value(
            CACHE_TOKEN_VERIFIER,
            &[TOKEN_VERIFIER_INTERFACE],
            verifier,
        ))
    });
    add(registry, PERSISTENT_REMEMBER_ME_HANDLER, |arguments| {
        let class = PERSISTENT_REMEMBER_ME_HANDLER;
        let token_provider = required(
            arguments,
            class,
            0,
            "tokenProvider",
            TOKEN_PROVIDER_INTERFACE,
            ServiceObject::<dyn TokenProviderInterface>::of,
        )?;
        let provider = required(
            arguments,
            class,
            1,
            "userProvider",
            "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface",
            user_provider_of,
        )?;
        let given = argument(arguments, 2, "requestStack");
        let stack = RequestStackObject::stack(&given)
            .ok_or_else(|| super::type_error(class, 2, "requestStack", REQUEST_STACK, &given))?;
        let options = remember_me_options(&argument(arguments, 3, "options"));
        let verifier = super::optional(
            arguments,
            class,
            5,
            "tokenVerifier",
            TOKEN_VERIFIER_INTERFACE,
            ServiceObject::<dyn TokenVerifierInterface>::of,
        )?;
        let properties = argument(arguments, 6, "signatureProperties");
        let properties = properties.as_array().map(|properties| {
            properties
                .values()
                .filter_map(Value::to_php_string)
                .map(|s| s.to_string_lossy().into_owned())
                .collect()
        });
        let accessor = PropertyAccessorObject::of(&argument(arguments, 7, "propertyAccessor"))
            .map(|accessor| accessor as persistent_remember_me_handler::PropertyAccessorRef);
        let handler = PersistentRememberMeHandler::new(
            token_provider,
            provider,
            stack,
            options,
            logger(&argument(arguments, 4, "logger")),
            verifier,
            properties,
            accessor,
            match argument(arguments, 8, "realm") {
                // without a realm, the token is not bound to a user provider
                Value::Null => None,
                realm => realm
                    .to_php_string()
                    .map(|realm| realm.to_string_lossy().into_owned()),
            },
        );
        Ok(handler_value(class, Arc::new(handler)))
    });
    add(
        registry,
        FirewallAwareRememberMeHandler::CLASS,
        |arguments| {
            let class = FirewallAwareRememberMeHandler::CLASS;
            let map = required(
                arguments,
                class,
                0,
                "firewallMap",
                "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallMap",
                ServiceObject::<FirewallMap>::of,
            )?;
            let locator = required(
                arguments,
                class,
                1,
                "rememberMeHandlerLocator",
                "Psr\\Container\\ContainerInterface",
                arc_of::<ServiceLocator>,
            )?;
            let given = argument(arguments, 2, "requestStack");
            let stack = RequestStackObject::stack(&given).ok_or_else(|| {
                super::type_error(class, 2, "requestStack", REQUEST_STACK, &given)
            })?;
            Ok(handler_value(
                class,
                Arc::new(FirewallAwareRememberMeHandler::new(map, locator, stack)),
            ))
        },
    );
    add(registry, DecoratedRememberMeHandler::CLASS, |arguments| {
        let class = DecoratedRememberMeHandler::CLASS;
        let handler = required(
            arguments,
            class,
            0,
            "handler",
            "Symfony\\Component\\Security\\Http\\RememberMe\\RememberMeHandlerInterface",
            remember_me_handler_of,
        )?;
        Ok(handler_value(
            class,
            Arc::new(DecoratedRememberMeHandler::new(handler)),
        ))
    });
    add(
        registry,
        check_remember_me_conditions_listener::CLASS,
        |arguments| {
            let options = argument(arguments, 0, "options")
                .as_array()
                .cloned()
                .unwrap_or_default();
            let always = option(&options, "always_remember_me").is_some_and(Value::is_truthy);
            let parameter = text(&options, "remember_me_parameter");
            Ok(subscriber(
                Arc::new(CheckRememberMeConditionsListener::new(
                    always,
                    parameter.as_deref(),
                    logger(&argument(arguments, 1, "logger")),
                )),
                &[],
            ))
        },
    );
    add(registry, remember_me_listener::CLASS, |arguments| {
        let handler = handler_argument(arguments, remember_me_listener::CLASS, 0)?;
        Ok(subscriber(
            Arc::new(RememberMeListener::new(
                handler,
                logger(&argument(arguments, 1, "logger")),
            )),
            &[],
        ))
    });
    add(registry, remember_me_authenticator::CLASS, |arguments| {
        let class = remember_me_authenticator::CLASS;
        let handler = handler_argument(arguments, class, 0)?;
        let token_storage = token_storage_argument(arguments, class, 1)?;
        let cookie_name = string(arguments, 2, "cookieName").unwrap_or_default();
        let authenticator: Arc<dyn AuthenticatorInterface> =
            Arc::new(RememberMeAuthenticator::new(
                handler,
                token_storage,
                &cookie_name,
                logger(&argument(arguments, 3, "logger")),
            ));
        Ok(AuthenticatorObject::value(&authenticator))
    });
}
