//! Port of Symfony\Bundle\SecurityBundle\Security\LazyFirewallContext.php:
//! a firewall context whose listeners run when the token is first read,
//! unless one of them must run now.
//!
//! A listener's error inside the token storage's initializer reaches the
//! reader as a security-core exception: one it threw as it is, any other
//! as a PHP exception of the same class and message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Security/LazyFirewallContext.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::Thrown;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::{Throwable, class_of};
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::TokenStorage;
use symfony_security_http::event::LazyResponseEvent;
use symfony_security_http::firewall::FirewallListenerInterface;
use symfony_security_http::firewall_map::FirewallExceptionListener;

use crate::security::firewall_config::FirewallConfig;
use crate::security::firewall_context::{
    FirewallContext, FirewallContextInterface, ListenerFactory,
};

/// `LazyFirewallContext::class`.
pub const LAZY_FIREWALL_CONTEXT: &str =
    "Symfony\\Bundle\\SecurityBundle\\Security\\LazyFirewallContext";

/// `class LazyFirewallContext extends FirewallContext implements
/// FirewallListenerInterface`.
pub struct LazyFirewallContext {
    parent: FirewallContext,
    token_storage: Arc<TokenStorage>,
    this: Weak<Self>,
}

/// A listener's error as the token storage's initializer gives it.
fn initializer_error(e: &Throwable) -> Error {
    if let Some(error) = e.downcast_ref::<Error>() {
        return error.clone();
    }
    Error::thrown(Thrown::new(class_of(&**e), e.to_string(), 0))
}

impl LazyFirewallContext {
    /// `new LazyFirewallContext($listeners, $exceptionListener,
    /// $logoutListener, $config, $tokenStorage)`.
    pub fn new(
        listeners: Vec<Arc<dyn FirewallListenerInterface>>,
        exception_listener: Option<Arc<dyn FirewallExceptionListener>>,
        logout_listener: Option<Arc<dyn FirewallListenerInterface>>,
        config: Option<Arc<FirewallConfig>>,
        token_storage: Arc<TokenStorage>,
    ) -> Arc<Self> {
        Self::with_parent(
            FirewallContext::new(listeners, exception_listener, logout_listener, config),
            token_storage,
        )
    }

    /// `new LazyFirewallContext($listeners, ...)` with an iterable:
    /// `listeners` makes them each time they are read.
    pub fn lazy(
        listeners: Arc<ListenerFactory>,
        exception_listener: Option<Arc<dyn FirewallExceptionListener>>,
        logout_listener: Option<Arc<dyn FirewallListenerInterface>>,
        config: Option<Arc<FirewallConfig>>,
        token_storage: Arc<TokenStorage>,
    ) -> Arc<Self> {
        Self::with_parent(
            FirewallContext::lazy(listeners, exception_listener, logout_listener, config),
            token_storage,
        )
    }

    fn with_parent(parent: FirewallContext, token_storage: Arc<TokenStorage>) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            parent,
            token_storage,
            this: this.clone(),
        })
    }

    /// The `FirewallContext` it extends.
    pub fn parent(&self) -> &FirewallContext {
        &self.parent
    }
}

impl FirewallContextInterface for LazyFirewallContext {
    fn is_lazy(&self) -> bool {
        true
    }

    fn get_config(&self) -> Option<Arc<FirewallConfig>> {
        self.parent.get_config()
    }

    /// `[$this]`.
    fn get_listeners(&self) -> Result<Vec<Arc<dyn FirewallListenerInterface>>, Throwable> {
        Ok(self.this.upgrade().map_or_else(Vec::new, |this| {
            vec![this as Arc<dyn FirewallListenerInterface>]
        }))
    }

    fn get_exception_listener(&self) -> Option<Arc<dyn FirewallExceptionListener>> {
        self.parent.get_exception_listener()
    }

    fn get_logout_listener(&self) -> Option<Arc<dyn FirewallListenerInterface>> {
        self.parent.get_logout_listener()
    }
}

impl FirewallListenerInterface for LazyFirewallContext {
    fn class(&self) -> &'static str {
        LAZY_FIREWALL_CONTEXT
    }

    fn supports(&self, _request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        Ok(Some(true))
    }

    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        let mut listeners = Vec::new();
        let request = event.get_request().clone();
        let mut lazy = true;

        for listener in self.parent.get_listeners()? {
            let supports = listener.supports(&request)?;
            if supports != Some(false) {
                listeners.push(listener);
                lazy = lazy && supports.is_none();
            }
        }

        if !lazy {
            for listener in &listeners {
                listener.authenticate(event)?;

                if event.has_response() {
                    return Ok(());
                }
            }

            return Ok(());
        }

        let event = event.clone();
        self.token_storage.set_initializer(Some(Box::new(move || {
            LazyResponseEvent::run(&event, &listeners).map_err(|e| initializer_error(&e))
        })));

        Ok(())
    }

    fn get_priority(&self) -> i64 {
        0
    }
}
