//! Port of Symfony\Component\Security\Http\FirewallMap.php and
//! FirewallMapInterface.php: the firewall listeners of each request
//! matcher.
//!
//! A firewall's exception and logout listeners are not ported: the map
//! holds them as [`RegisteredListener`]s (`register()`/`unregister()` on a
//! dispatcher) and [`FirewallListenerInterface`]s.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http FirewallMap.php FirewallMapInterface.php

use std::sync::Arc;

use symfony_event_dispatcher::EventDispatcherInterface;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::Throwable;

use crate::firewall::firewall_listener_interface::FirewallListenerInterface;

/// A listener the firewall registers on the dispatcher for the request
/// (an `ExceptionListener`).
pub trait RegisteredListener: Send + Sync {
    /// `register($dispatcher)`.
    fn register(&self, dispatcher: &dyn EventDispatcherInterface) -> Result<(), Throwable>;

    /// `unregister($dispatcher)`.
    fn unregister(&self, dispatcher: &dyn EventDispatcherInterface) -> Result<(), Throwable>;
}

/// What `getListeners()` returns: the authentication listeners, the
/// exception listener and the logout listener.
#[derive(Clone, Default)]
pub struct FirewallListeners {
    pub authentication: Vec<Arc<dyn FirewallListenerInterface>>,
    pub exception: Option<Arc<dyn RegisteredListener>>,
    pub logout: Option<Arc<dyn FirewallListenerInterface>>,
}

/// `interface FirewallMapInterface`.
pub trait FirewallMapInterface: Send + Sync {
    /// `getListeners($request)`.
    fn get_listeners(&self, request: &RequestHandle) -> Result<FirewallListeners, Throwable>;
}

/// `class FirewallMap`.
#[derive(Default)]
pub struct FirewallMap {
    map: Vec<(Option<Arc<dyn RequestMatcherInterface>>, FirewallListeners)>,
}

impl FirewallMap {
    /// `new FirewallMap()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `add($requestMatcher, $listeners, $exceptionListener,
    /// $logoutListener)`.
    pub fn add(
        &mut self,
        request_matcher: Option<Arc<dyn RequestMatcherInterface>>,
        listeners: FirewallListeners,
    ) {
        self.map.push((request_matcher, listeners));
    }
}

impl FirewallMapInterface for FirewallMap {
    fn get_listeners(&self, request: &RequestHandle) -> Result<FirewallListeners, Throwable> {
        for (matcher, listeners) in &self.map {
            let matches = match matcher {
                None => true,
                Some(matcher) => request.with_mut(|request| matcher.matches(request))?,
            };
            if matches {
                return Ok(listeners.clone());
            }
        }

        Ok(FirewallListeners::default())
    }
}
