//! Port of Symfony\Bundle\SecurityBundle\Security\FirewallContext.php:
//! the listeners and the configuration of one firewall.
//!
//! The bundle's firewall map gets a context from the container: a
//! [`FirewallContext`] or a `LazyFirewallContext`, both
//! [`FirewallContextInterface`]s here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Security/FirewallContext.php

use std::sync::{Arc, Mutex, PoisonError};

use symfony_security_http::firewall::FirewallListenerInterface;
use symfony_security_http::firewall_map::RegisteredListener;

use crate::security::firewall_config::FirewallConfig;

/// `FirewallContext::class`.
pub const FIREWALL_CONTEXT: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallContext";

/// What `FirewallMap` reads of a firewall context.
pub trait FirewallContextInterface: Send + Sync {
    /// `getConfig()`.
    fn get_config(&self) -> Option<Arc<FirewallConfig>>;

    /// `getListeners()`.
    fn get_listeners(&self) -> Vec<Arc<dyn FirewallListenerInterface>>;

    /// `getExceptionListener()`.
    fn get_exception_listener(&self) -> Option<Arc<dyn RegisteredListener>>;

    /// `getLogoutListener()`.
    fn get_logout_listener(&self) -> Option<Arc<dyn FirewallListenerInterface>>;
}

/// `class FirewallContext`.
#[derive(Default)]
pub struct FirewallContext {
    listeners: Mutex<Vec<Arc<dyn FirewallListenerInterface>>>,
    exception_listener: Option<Arc<dyn RegisteredListener>>,
    logout_listener: Option<Arc<dyn FirewallListenerInterface>>,
    config: Option<Arc<FirewallConfig>>,
}

impl FirewallContext {
    /// `new FirewallContext($listeners, $exceptionListener,
    /// $logoutListener, $config)`.
    pub fn new(
        listeners: Vec<Arc<dyn FirewallListenerInterface>>,
        exception_listener: Option<Arc<dyn RegisteredListener>>,
        logout_listener: Option<Arc<dyn FirewallListenerInterface>>,
        config: Option<Arc<FirewallConfig>>,
    ) -> Self {
        Self {
            listeners: Mutex::new(listeners),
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
            .unwrap_or_else(PoisonError::into_inner) = listeners;
    }
}

impl FirewallContextInterface for FirewallContext {
    fn get_config(&self) -> Option<Arc<FirewallConfig>> {
        self.config.clone()
    }

    fn get_listeners(&self) -> Vec<Arc<dyn FirewallListenerInterface>> {
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn get_exception_listener(&self) -> Option<Arc<dyn RegisteredListener>> {
        self.exception_listener.clone()
    }

    fn get_logout_listener(&self) -> Option<Arc<dyn FirewallListenerInterface>> {
        self.logout_listener.clone()
    }
}
