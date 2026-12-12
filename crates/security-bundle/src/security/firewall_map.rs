//! Port of Symfony\Bundle\SecurityBundle\Security\FirewallMap.php: the
//! firewall map of the bundle, whose contexts are services.
//!
//! The container is a [`FirewallContextLocator`]: the context of a
//! service id.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Security/FirewallMap.php

use std::sync::Arc;

use php_value::Value;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_security_http::firewall_map::{FirewallListeners, FirewallMapInterface};

use crate::security::firewall_config::FirewallConfig;
use crate::security::firewall_context::FirewallContextInterface;

/// `FirewallMap::class`.
pub const FIREWALL_MAP: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallMap";

const FIREWALL_CONTEXT: &str = "_firewall_context";

/// `$this->container->get($contextId)`.
pub trait FirewallContextLocator: Send + Sync {
    /// The firewall context of the service id.
    ///
    /// # Errors
    ///
    /// What the container throws.
    fn get(&self, context_id: &str) -> Result<Arc<dyn FirewallContextInterface>, Throwable>;
}

/// A context service id and the request matcher of its firewall.
pub type MapEntry = (String, Option<Arc<dyn RequestMatcherInterface>>);

/// An `iterable` map that is iterated anew at each use (the container's
/// iterator, whose values are resolved only then).
pub type MapFactory = dyn Fn() -> Result<Vec<MapEntry>, Throwable> + Send + Sync;

/// The `$map` of a [`FirewallMap`].
enum Map {
    /// An array.
    List(Vec<MapEntry>),
    /// An iterator.
    Iterable(Arc<MapFactory>),
}

/// `class FirewallMap implements FirewallMapInterface`.
pub struct FirewallMap {
    container: Arc<dyn FirewallContextLocator>,
    map: Map,
}

impl FirewallMap {
    /// `new FirewallMap($container, $map)`: context service ids to the
    /// request matchers of their firewalls (`null` matches every request).
    pub fn new(container: Arc<dyn FirewallContextLocator>, map: Vec<MapEntry>) -> Self {
        Self {
            container,
            map: Map::List(map),
        }
    }

    /// `new FirewallMap($container, $map)` with an iterator as `$map`:
    /// `map` gives its entries at each use.
    pub fn lazy(container: Arc<dyn FirewallContextLocator>, map: Arc<MapFactory>) -> Self {
        Self {
            container,
            map: Map::Iterable(map),
        }
    }

    /// The entries of the map, iterated now.
    fn entries(&self) -> Result<Vec<MapEntry>, Throwable> {
        match &self.map {
            Map::List(map) => Ok(map.clone()),
            Map::Iterable(map) => map(),
        }
    }

    /// `getFirewallConfig($request)`.
    ///
    /// # Errors
    ///
    /// What a request matcher or the container throws.
    pub fn get_firewall_config(
        &self,
        request: &RequestHandle,
    ) -> Result<Option<Arc<FirewallConfig>>, Throwable> {
        Ok(self
            .get_firewall_context(request)?
            .and_then(|context| context.get_config()))
    }

    /// `getFirewallContext($request)`.
    fn get_firewall_context(
        &self,
        request: &RequestHandle,
    ) -> Result<Option<Arc<dyn FirewallContextInterface>>, Throwable> {
        let stored = request.with(|r| {
            let attributes = r.attributes();
            attributes
                .has(FIREWALL_CONTEXT)
                .then(|| attributes.get(FIREWALL_CONTEXT, Value::Null))
        });
        if let Some(stored_context_id) = stored {
            for (context_id, _) in self.entries()? {
                if stored_context_id.identical(&Value::from(context_id.as_str())) {
                    return self.container.get(&context_id).map(Some);
                }
            }

            request.with_mut(|r| r.attributes_mut().remove(FIREWALL_CONTEXT));
        }

        for (context_id, request_matcher) in self.entries()? {
            let matches = match request_matcher {
                None => true,
                Some(matcher) => request.with_mut(|r| matcher.matches(r))?,
            };
            if matches {
                request.with_mut(|r| {
                    r.attributes_mut()
                        .set(FIREWALL_CONTEXT, Value::from(context_id.as_str()));
                });

                return self.container.get(&context_id).map(Some);
            }
        }

        Ok(None)
    }
}

impl FirewallMapInterface for FirewallMap {
    fn get_listeners(&self, request: &RequestHandle) -> Result<FirewallListeners, Throwable> {
        let Some(context) = self.get_firewall_context(request)? else {
            return Ok(FirewallListeners::default());
        };

        Ok(FirewallListeners {
            authentication: context.get_listeners()?,
            exception: context.get_exception_listener(),
            logout: context.get_logout_listener(),
        })
    }
}

impl symfony_security_http::impersonate::SwitchUserConfigs for FirewallMap {
    /// `$this->getFirewallConfig($request)->getSwitchUser()`, as
    /// `ImpersonateUrlGenerator` calls it.
    fn get_switch_user(
        &self,
        request: &RequestHandle,
    ) -> Result<Option<php_value::PhpArray>, Throwable> {
        let Some(config) = self.get_firewall_config(request)? else {
            return Err(Arc::new(php_value::Thrown::new(
                "Error",
                "Call to a member function getSwitchUser() on null",
                0,
            )) as Throwable);
        };
        Ok(config.get_switch_user().cloned())
    }
}
