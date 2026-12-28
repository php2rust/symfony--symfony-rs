//! The constructors of the login throttling services
//! (`security_authenticator.php` and the services `LoginThrottlingFactory`
//! makes): `DefaultLoginRateLimiter` and `LoginThrottlingListener`.
//!
//! Upstream: none

use std::sync::Arc;

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_http_foundation::rate_limiter::RequestRateLimiterInterface;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::services::argument;
use symfony_rate_limiter::service_object::{
    RATE_LIMITER_FACTORY_INTERFACE, RateLimiterFactoryObject,
};
use symfony_security_http::event_listener::{LoginThrottlingListener, login_throttling_listener};
use symfony_security_http::rate_limiter::DefaultLoginRateLimiter;

use super::object::ServiceObject;
use super::{add, required, string, subscriber};

/// `DefaultLoginRateLimiter::class`.
const DEFAULT_LOGIN_RATE_LIMITER: &str =
    "Symfony\\Component\\Security\\Http\\RateLimiter\\DefaultLoginRateLimiter";

/// `RequestRateLimiterInterface::class`.
const REQUEST_RATE_LIMITER_INTERFACE: &str =
    "Symfony\\Component\\HttpFoundation\\RateLimiter\\RequestRateLimiterInterface";

/// The interfaces of a request rate limiter service.
const REQUEST_RATE_LIMITER_INTERFACES: &[&str] = &[
    REQUEST_RATE_LIMITER_INTERFACE,
    "Symfony\\Component\\HttpFoundation\\RateLimiter\\PeekableRequestRateLimiterInterface",
];

pub(super) fn register_classes(registry: &mut ClassRegistry) {
    // `new DefaultLoginRateLimiter($globalFactory, $localFactory, $secret)`.
    add(registry, DEFAULT_LOGIN_RATE_LIMITER, |arguments| {
        let class = DEFAULT_LOGIN_RATE_LIMITER;
        let global = required(
            arguments,
            class,
            0,
            "globalFactory",
            RATE_LIMITER_FACTORY_INTERFACE,
            RateLimiterFactoryObject::of,
        )?;
        let local = required(
            arguments,
            class,
            1,
            "localFactory",
            RATE_LIMITER_FACTORY_INTERFACE,
            RateLimiterFactoryObject::of,
        )?;
        let secret = string(arguments, 2, "secret").unwrap_or_default();
        let limiter = DefaultLoginRateLimiter::new(global, local, &secret)
            .map_err(|e| Error::new(ErrorKind::Other(e.class.name()), e.message))?;
        Ok(ServiceObject::<dyn RequestRateLimiterInterface>::value(
            class,
            REQUEST_RATE_LIMITER_INTERFACES,
            Arc::new(limiter),
        ))
    });
    // `new LoginThrottlingListener($requestStack, $limiter, $limiterName =
    // null, $stateless = true)`.
    add(registry, login_throttling_listener::CLASS, |arguments| {
        let class = login_throttling_listener::CLASS;
        let given = argument(arguments, 0, "requestStack");
        let stack = RequestStackObject::stack(&given).ok_or_else(|| {
            super::type_error(
                class,
                0,
                "requestStack",
                "Symfony\\Component\\HttpFoundation\\RequestStack",
                &given,
            )
        })?;
        let limiter = required(
            arguments,
            class,
            1,
            "limiter",
            REQUEST_RATE_LIMITER_INTERFACE,
            ServiceObject::<dyn RequestRateLimiterInterface>::of,
        )?;
        let limiter_name = string(arguments, 2, "limiterName");
        let stateless = argument(arguments, 3, "stateless");
        let stateless = stateless.is_null() || stateless.is_truthy();
        Ok(subscriber(
            Arc::new(LoginThrottlingListener::new(
                stack,
                limiter,
                stateless,
                limiter_name,
            )),
            &[],
        ))
    });
}
