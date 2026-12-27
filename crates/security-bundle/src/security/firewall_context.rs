//! Port of Symfony\Bundle\SecurityBundle\Security\FirewallContext.php:
//! the listeners and the configuration of one firewall.
//!
//! The bundle's firewall map gets a context from the container: a
//! [`FirewallContext`] or a `LazyFirewallContext`, both
//! [`FirewallContextInterface`]s here. Its listeners are a list or, as
//! the container's iterable is, made on each `getListeners()`
//! ([`FirewallContext::lazy`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Security/FirewallContext.php

use std::sync::{Arc, Mutex, PoisonError};

use symfony_http_kernel::exception::Throwable;
use symfony_security_http::firewall::FirewallListenerInterface;
use symfony_security_http::firewall_map::FirewallExceptionListener;

use crate::security::firewall_config::FirewallConfig;

/// `FirewallContext::class`.
pub const FIREWALL_CONTEXT: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallContext";

/// What `FirewallMap` reads of a firewall context.
pub trait FirewallContextInterface: Send + Sync {
    /// `getConfig()`.
    fn get_config(&self) -> Option<Arc<FirewallConfig>>;

    /// `getListeners()`.
    ///
    /// # Errors
    ///
    /// What making a listener of the container's iterable throws.
    fn get_listeners(&self) -> Result<Vec<Arc<dyn FirewallListenerInterface>>, Throwable>;

    /// `getExceptionListener()`.
    fn get_exception_listener(&self) -> Option<Arc<dyn FirewallExceptionListener>>;

    /// `getLogoutListener()`.
    fn get_logout_listener(&self) -> Option<Arc<dyn FirewallListenerInterface>>;

    /// `$context instanceof LazyFirewallContext`.
    fn is_lazy(&self) -> bool {
        false
    }
}

/// What makes the listeners of a lazy context: the container's iterable.
pub type ListenerFactory =
    dyn Fn() -> Result<Vec<Arc<dyn FirewallListenerInterface>>, Throwable> + Send + Sync;

/// `$this->listeners`: a list, or the iterable that makes them.
enum Listeners {
    List(Vec<Arc<dyn FirewallListenerInterface>>),
    Iterable(Arc<ListenerFactory>),
}

impl Default for Listeners {
    fn default() -> Self {
        Self::List(Vec::new())
    }
}

/// `class FirewallContext`.
#[derive(Default)]
pub struct FirewallContext {
    listeners: Mutex<Listeners>,
    exception_listener: Option<Arc<dyn FirewallExceptionListener>>,
    logout_listener: Option<Arc<dyn FirewallListenerInterface>>,
    config: Option<Arc<FirewallConfig>>,
}

impl FirewallContext {
    /// `new FirewallContext($listeners, $exceptionListener,
    /// $logoutListener, $config)`.
    pub fn new(
        listeners: Vec<Arc<dyn FirewallListenerInterface>>,
        exception_listener: Option<Arc<dyn FirewallExceptionListener>>,
        logout_listener: Option<Arc<dyn FirewallListenerInterface>>,
        config: Option<Arc<FirewallConfig>>,
    ) -> Self {
        Self {
            listeners: Mutex::new(Listeners::List(listeners)),
            exception_listener,
            logout_listener,
            config,
        }
    }

    /// `new FirewallContext($listeners, ...)` with an iterable: `listeners`
    /// makes them on each `getListeners()`.
    pub fn lazy(
        listeners: Arc<ListenerFactory>,
        exception_listener: Option<Arc<dyn FirewallExceptionListener>>,
        logout_listener: Option<Arc<dyn FirewallListenerInterface>>,
        config: Option<Arc<FirewallConfig>>,
    ) -> Self {
        Self {
            listeners: Mutex::new(Listeners::Iterable(listeners)),
            exception_listener,
            logout_listener,
            config,
        }
    }

    /// `$this->listeners = $listeners`, as `TraceableFirewallListener`
    /// does through a bound closure.
    pub fn set_listeners(&self, listeners: Vec<Arc<dyn FirewallListenerInterface>>) {
        *self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Listeners::List(listeners);
    }
}

impl FirewallContextInterface for FirewallContext {
    fn get_config(&self) -> Option<Arc<FirewallConfig>> {
        self.config.clone()
    }

    fn get_listeners(&self) -> Result<Vec<Arc<dyn FirewallListenerInterface>>, Throwable> {
        let factory = match &*self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
        {
            Listeners::List(listeners) => return Ok(listeners.clone()),
            Listeners::Iterable(factory) => Arc::clone(factory),
        };
        factory()
    }

    fn get_exception_listener(&self) -> Option<Arc<dyn FirewallExceptionListener>> {
        self.exception_listener.clone()
    }

    fn get_logout_listener(&self) -> Option<Arc<dyn FirewallListenerInterface>> {
        self.logout_listener.clone()
    }
}
