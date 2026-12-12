//! Port of Symfony\Component\Security\Http\Firewall\AuthenticatorManagerListener.php:
//! the firewall listener that runs the authenticator manager.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/AuthenticatorManagerListener.php

use std::sync::Arc;

use php_value::Handle;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;

use crate::authentication::authenticator_manager::AuthenticatorManagerInterface;
use crate::firewall::firewall_listener_interface::FirewallListenerInterface;

/// `AuthenticatorManagerListener::class`.
pub const AUTHENTICATOR_MANAGER_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\Firewall\\AuthenticatorManagerListener";

/// `class AuthenticatorManagerListener extends AbstractListener`.
pub struct AuthenticatorManagerListener {
    authenticator_manager: Arc<dyn AuthenticatorManagerInterface>,
}

impl AuthenticatorManagerListener {
    /// `new AuthenticatorManagerListener($authenticatorManager)`.
    pub fn new(authenticator_manager: Arc<dyn AuthenticatorManagerInterface>) -> Self {
        Self {
            authenticator_manager,
        }
    }
}

impl FirewallListenerInterface for AuthenticatorManagerListener {
    fn class(&self) -> &'static str {
        AUTHENTICATOR_MANAGER_LISTENER
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        self.authenticator_manager.supports(request)
    }

    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        let request = event.get_request().clone();
        if let Some(response) = self.authenticator_manager.authenticate_request(&request)? {
            event.set_response(Handle::new(response));
        }

        Ok(())
    }
}
