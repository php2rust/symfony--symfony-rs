//! The rate limiter services of `FrameworkBundle`: the ones of
//! symfony/rate-limiter's own bundle, and http-kernel's
//! `RateLimitAttributeListener` over the services tagged `rate_limiter`.
//!
//! Upstream: none

use std::sync::Arc;

use symfony_dependency_injection::bundle_support::service::{add_class, argument, type_error};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::expression_services::ExpressionLanguageObject;
use symfony_http_kernel::rate_limit_attribute_listener::{
    self, RateLimitAttributeListener, RateLimiterProvider,
};
use symfony_http_kernel::services::arc_of;
use symfony_rate_limiter::RateLimiterFactoryInterface;
use symfony_rate_limiter::service_object::RateLimiterFactoryObject;

/// The limiters of the attribute listener: the locator of the services
/// tagged `rate_limiter`.
struct LocatedLimiters(Arc<ServiceLocator>);

impl RateLimiterProvider for LocatedLimiters {
    fn has(&self, id: &str) -> bool {
        self.0.has(id)
    }

    fn get(
        &self,
        id: &str,
    ) -> std::result::Result<Arc<dyn RateLimiterFactoryInterface>, Throwable> {
        let service = self.0.get(id).map_err(|e| Arc::new(e) as Throwable)?;
        RateLimiterFactoryObject::of(&service).ok_or_else(|| {
            Arc::new(Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "The service \"{id}\" must be a Symfony\\Component\\RateLimiter\\RateLimiterFactoryInterface, {} given",
                    service.debug_type()
                ),
            )) as Throwable
        })
    }

    fn provided_services(&self) -> Vec<String> {
        self.0
            .get_provided_services()
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }
}

/// Declares the constructors to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    symfony_rate_limiter_dependency_injection::services::register_classes(registry);
    // `new RateLimitAttributeListener($limiters, $expressionLanguage)`.
    add_class(
        registry,
        rate_limit_attribute_listener::CLASS,
        &[],
        |arguments| {
            let given = argument(arguments, 0, "limiters");
            let limiters = arc_of::<ServiceLocator>(&given).ok_or_else(|| {
                type_error(
                    rate_limit_attribute_listener::CLASS,
                    0,
                    "limiters",
                    "Symfony\\Contracts\\Service\\ServiceProviderInterface",
                    &given,
                )
            })?;
            let listener = RateLimitAttributeListener::new(
                Arc::new(LocatedLimiters(limiters)),
                ExpressionLanguageObject::created(&argument(arguments, 1, "expressionLanguage"))?,
            );
            Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
        },
    );
}
