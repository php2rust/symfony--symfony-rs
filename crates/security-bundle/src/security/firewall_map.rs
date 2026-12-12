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

/// `class FirewallMap implements FirewallMapInterface`.
pub struct FirewallMap {
    container: Arc<dyn FirewallContextLocator>,
    map: Vec<(String, Option<Arc<dyn RequestMatcherInterface>>)>,
}

impl FirewallMap {
    /// `new FirewallMap($container, $map)`: context service ids to the
    /// request matchers of their firewalls (`null` matches every request).
    pub fn new(
        container: Arc<dyn FirewallContextLocator>,
        map: Vec<(String, Option<Arc<dyn RequestMatcherInterface>>)>,
    ) -> Self {
        Self { container, map }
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
            for (context_id, _) in &self.map {
                if stored_context_id.identical(&Value::from(context_id.as_str())) {
                    return self.container.get(context_id).map(Some);
                }
            }

            request.with_mut(|r| r.attributes_mut().remove(FIREWALL_CONTEXT));
        }

        for (context_id, request_matcher) in &self.map {
            let matches = match request_matcher {
                None => true,
                Some(matcher) => request.with_mut(|r| matcher.matches(r))?,
            };
            if matches {
                request.with_mut(|r| {
                    r.attributes_mut()
                        .set(FIREWALL_CONTEXT, Value::from(context_id.as_str()));
                });

                return self.container.get(context_id).map(Some);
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
            authentication: context.get_listeners(),
            exception: context.get_exception_listener(),
            logout: context.get_logout_listener(),
        })
    }
}
