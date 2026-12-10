//! `Symfony\Component\Routing\Loader\Configurator`: the PHP routing
//! configurators (feature `config`) and `RoutesReference`.
//!
//! PHP objects are handles, and a configurator's `__destruct()` adds its
//! routes to the collection it came from. Here the collections the
//! configurators share are [`RouteCollectionObject`]s, and dropping
//! the last handle of an `ImportConfigurator` or a
//! `CollectionConfigurator` does what `__destruct()` does. An error met
//! there goes to the [`ErrorSlot`] the `PhpFileLoader` reads when the
//! file's configurator callable returns.
//!
//! Upstream: none
//!
//! [`RouteCollectionObject`]: crate::route_collection::RouteCollectionObject

mod routes_reference;

pub use routes_reference::RoutesReference;

#[cfg(feature = "config")]
pub mod alias_configurator;
#[cfg(feature = "config")]
pub mod collection_configurator;
#[cfg(feature = "config")]
pub mod import_configurator;
#[cfg(feature = "config")]
pub mod route_configurator;
#[cfg(feature = "config")]
pub mod routing_configurator;
#[cfg(feature = "config")]
pub mod traits;

#[cfg(feature = "config")]
pub use alias_configurator::AliasConfigurator;
#[cfg(feature = "config")]
pub use collection_configurator::CollectionConfigurator;
#[cfg(feature = "config")]
pub use import_configurator::ImportConfigurator;
#[cfg(feature = "config")]
pub use route_configurator::RouteConfigurator;
#[cfg(feature = "config")]
pub use routing_configurator::RoutingConfigurator;
#[cfg(feature = "config")]
pub use traits::{AddTrait, RouteTrait};

/// The errors configurators met when they were dropped (PHP's
/// `__destruct()`), in order.
#[cfg(feature = "config")]
#[derive(Debug, Clone, Default)]
pub struct ErrorSlot(std::sync::Arc<std::sync::Mutex<Vec<symfony_config::Error>>>);

#[cfg(feature = "config")]
impl ErrorSlot {
    /// Keeps an error.
    pub(crate) fn keep(&self, error: symfony_config::Error) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(error);
    }

    /// The first error kept, if any; the slot is emptied.
    pub fn take(&self) -> Option<symfony_config::Error> {
        let mut errors = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let first = (!errors.is_empty()).then(|| errors.remove(0));
        errors.clear();
        first
    }
}
