//! The constructors of the login link services
//! (`security_authenticator_login_link.php` and the services
//! `LoginLinkFactory` makes of them): the expired link storage, the login
//! link handler, the firewall-aware handler and the authenticator.
//!
//! The signature hasher's constructor is the remember-me one
//! (`remember_me.rs`): it takes the expired link storage of this file.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_cache::adapter::{AdapterInterface, SharedAdapter};
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::services::{arc_of, argument};
use symfony_security_core::signature::{ExpiredSignatureStorage, SignatureHasher};
use symfony_security_http::authenticator::login_link_authenticator::{
    self, LoginLinkAuthenticator,
};
use symfony_security_http::login_link::{
    LoginLinkHandler, LoginLinkHandlerInterface, LoginLinkOptions,
};

use super::authenticators::{
    arc, authenticator, failure_handler_of, http_utils, success_handler_of,
};
use super::object::ServiceObject;
use super::router::Router;
use super::{add, required, user_provider_of};
use crate::login_link::FirewallAwareLoginLinkHandler;
use crate::login_link::firewall_aware_login_link_handler::login_link_handler_of;
use crate::security::FirewallMap;

/// `ExpiredSignatureStorage::class`.
pub(super) const EXPIRED_SIGNATURE_STORAGE: &str =
    "Symfony\\Component\\Security\\Core\\Signature\\ExpiredSignatureStorage";

/// `LoginLinkHandler::class`.
const LOGIN_LINK_HANDLER: &str = "Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkHandler";

/// `FirewallAwareLoginLinkHandler::class`.
const FIREWALL_AWARE_LOGIN_LINK_HANDLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\LoginLink\\FirewallAwareLoginLinkHandler";

/// The interfaces of a login link handler service.
const HANDLER_INTERFACES: &[&str] =
    &["Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkHandlerInterface"];

/// `RequestStack::class`.
const REQUEST_STACK: &str = "Symfony\\Component\\HttpFoundation\\RequestStack";

/// The `ExpiredSignatureStorage` service: its pool and lifetime. Each
/// signature hasher that gets the service makes its storage of them, so
/// that all count the uses in the same pool.
pub(super) struct ExpiredSignatureStorageService {
    pool: Arc<dyn AdapterInterface>,
    lifetime: i64,
}

impl ExpiredSignatureStorageService {
    /// A storage over the service's pool.
    pub(super) fn storage(&self) -> ExpiredSignatureStorage {
        ExpiredSignatureStorage::new(SharedAdapter(Arc::clone(&self.pool)), self.lifetime)
    }
}

/// The value of `key` in `options`, when it is set and not `null`.
fn option<'a>(options: &'a PhpArray, key: &str) -> Option<&'a Value> {
    options
        .get(&Key::from(key))
        .filter(|value| !value.is_null())
}

/// A login link handler service.
fn handler_value(class: &str, handler: Arc<dyn LoginLinkHandlerInterface>) -> Value {
    ServiceObject::value(class, HANDLER_INTERFACES, handler)
}

/// Declares to `registry` the constructors of the login link services.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, EXPIRED_SIGNATURE_STORAGE, |arguments| {
        let pool = required(
            arguments,
            EXPIRED_SIGNATURE_STORAGE,
            0,
            "cache",
            "Psr\\Cache\\CacheItemPoolInterface",
            pool_of,
        )?;
        let lifetime =
            php2rs_compatibility_tools::value::ops::to_int(&argument(arguments, 1, "lifetime"));
        Ok(ServiceObject::value(
            EXPIRED_SIGNATURE_STORAGE,
            &[],
            Arc::new(ExpiredSignatureStorageService { pool, lifetime }),
        ))
    });
    add(registry, LOGIN_LINK_HANDLER, |arguments| {
        let class = LOGIN_LINK_HANDLER;
        let router = argument(arguments, 0, "urlGenerator");
        if router.as_object().is_none() {
            return Err(super::type_error(
                class,
                0,
                "urlGenerator",
                "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface",
                &router,
            ));
        }
        let provider = required(
            arguments,
            class,
            1,
            "userProvider",
            "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface",
            user_provider_of,
        )?;
        let hasher = required(
            arguments,
            class,
            2,
            "signatureHasher",
            "Symfony\\Component\\Security\\Core\\Signature\\SignatureHasher",
            ServiceObject::<SignatureHasher>::of,
        )?;
        let given = argument(arguments, 3, "options")
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut options = LoginLinkOptions::default();
        if let Some(route) = option(&given, "route_name").and_then(Value::to_php_string) {
            options.route_name = Some(route.to_string_lossy().into_owned());
        }
        if let Some(lifetime) = option(&given, "lifetime") {
            options.lifetime = php2rs_compatibility_tools::value::ops::to_int(lifetime);
        }
        let mut handler =
            LoginLinkHandler::new(Arc::new(Router(router)), provider, hasher, options);
        if let Some(clock) = super::clock(arguments, class, 4, "clock")? {
            handler = handler.with_clock(clock);
        }
        Ok(handler_value(class, Arc::new(handler)))
    });
    add(registry, FIREWALL_AWARE_LOGIN_LINK_HANDLER, |arguments| {
        let class = FIREWALL_AWARE_LOGIN_LINK_HANDLER;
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
            "loginLinkHandlerLocator",
            "Psr\\Container\\ContainerInterface",
            arc_of::<ServiceLocator>,
        )?;
        let given = argument(arguments, 2, "requestStack");
        let stack = RequestStackObject::stack(&given)
            .ok_or_else(|| super::type_error(class, 2, "requestStack", REQUEST_STACK, &given))?;
        Ok(handler_value(
            class,
            Arc::new(FirewallAwareLoginLinkHandler::new(map, locator, stack)),
        ))
    });
    add(registry, login_link_authenticator::CLASS, |arguments| {
        let class = login_link_authenticator::CLASS;
        let handler = required(
            arguments,
            class,
            0,
            "loginLinkHandler",
            HANDLER_INTERFACES[0],
            login_link_handler_of,
        )?;
        let success = required(
            arguments,
            class,
            2,
            "successHandler",
            "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationSuccessHandlerInterface",
            success_handler_of,
        )?;
        let failure = required(
            arguments,
            class,
            3,
            "failureHandler",
            "Symfony\\Component\\Security\\Http\\Authentication\\AuthenticationFailureHandlerInterface",
            failure_handler_of,
        )?;
        let options = argument(arguments, 4, "options")
            .as_array()
            .cloned()
            .unwrap_or_default();
        let check_route = option(&options, "check_route")
            .and_then(Value::to_php_string)
            .map(|route| route.to_string_lossy().into_owned());
        let check_post_only = option(&options, "check_post_only").is_some_and(Value::is_truthy);
        Ok(authenticator(&arc(LoginLinkAuthenticator::new(
            handler,
            http_utils(arguments, class, 1)?,
            success,
            failure,
            check_route.as_deref(),
            check_post_only,
        ))))
    });
}
