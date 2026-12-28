//! The `#[Lock]` services of `FrameworkBundle`: http-kernel's
//! `LockAttributeListener` over the services tagged `lock.factory`, and
//! its `LockValueResolver`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::bundle_support::service::{add_class, argument, type_error};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::dependency_injection::{CallableObject, callable_of};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::exception::{Throwable, to_thrown};
use symfony_http_kernel::expression_services::ExpressionLanguageObject;
use symfony_http_kernel::lock_attribute_listener::{self, LockAttributeListener};
use symfony_http_kernel::lock_value_resolver::LockValueResolver;
use symfony_http_kernel::request_lock::{LockFactoryProvider, RequestLockFactory};
use symfony_http_kernel::services::arc_of;
use symfony_lock::dependency_injection::lock_factory_of;

/// The lock factories of the attribute listener: the locator of the
/// services tagged `lock.factory`.
struct LocatedFactories(Arc<ServiceLocator>);

impl LockFactoryProvider for LocatedFactories {
    fn has(&self, id: &str) -> bool {
        self.0.has(id)
    }

    fn get(&self, id: &str) -> std::result::Result<Arc<dyn RequestLockFactory>, Throwable> {
        let service = self.0.get(id).map_err(|e| Arc::new(e) as Throwable)?;
        match lock_factory_of(&service) {
            Some(factory) => Ok(Arc::new(factory)),
            None => Err(Arc::new(Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "The service \"{id}\" must be a Symfony\\Component\\Lock\\LockFactory, {} given",
                    service.debug_type()
                ),
            ))),
        }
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
    add_class(
        registry,
        lock_attribute_listener::CLASS,
        &[
            "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface",
            "Symfony\\Contracts\\Service\\ResetInterface",
        ],
        |arguments| {
            let given = argument(arguments, 0, "lockFactories");
            let factories = arc_of::<ServiceLocator>(&given).ok_or_else(|| {
                type_error(
                    lock_attribute_listener::CLASS,
                    0,
                    "lockFactories",
                    "Symfony\\Contracts\\Service\\ServiceProviderInterface",
                    &given,
                )
            })?;
            let given = argument(arguments, 1, "requestStack");
            let request_stack = RequestStackObject::stack(&given).ok_or_else(|| {
                type_error(
                    lock_attribute_listener::CLASS,
                    1,
                    "requestStack",
                    "Symfony\\Component\\HttpFoundation\\RequestStack",
                    &given,
                )
            })?;
            let listener = LockAttributeListener::new(
                Arc::new(LocatedFactories(factories)),
                request_stack,
                ExpressionLanguageObject::created(&argument(arguments, 2, "expressionLanguage"))?,
            );
            let resettable = listener.clone();
            Ok(CallableObject::subscriber(Arc::new(listener))
                .with_methods(&["reset"], move |name, _| {
                    name.eq_ignore_ascii_case("reset").then(|| {
                        resettable
                            .reset()
                            .map(|()| Value::Null)
                            .map_err(|e| to_thrown(&*e))
                    })
                })
                .into_value())
        },
    );
    add_class(
        registry,
        LockValueResolver::CLASS,
        &[
            "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface",
            "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface",
        ],
        |arguments| {
            let given = argument(arguments, 0, "lockAttributeListener");
            let listener = callable_of(&given)
                .and_then(|listener| listener.downcast_ref::<LockAttributeListener>().cloned())
                .ok_or_else(|| {
                    type_error(
                        LockValueResolver::CLASS,
                        0,
                        "lockAttributeListener",
                        lock_attribute_listener::CLASS,
                        &given,
                    )
                })?;
            Ok(CallableObject::subscriber(Arc::new(LockValueResolver::new(listener))).into_value())
        },
    );
}
