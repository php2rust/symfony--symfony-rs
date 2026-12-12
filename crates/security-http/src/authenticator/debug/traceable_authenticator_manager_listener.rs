//! Port of Symfony\Component\Security\Http\Authenticator\Debug\TraceableAuthenticatorManagerListener.php:
//! decorates the authenticator manager listener to collect the
//! authenticators of the request.
//!
//! `TraceableAuthenticator` is not ported (it needs `Passport`): the
//! authenticators are collected as they are, unwrapped, and
//! `getAuthenticatorsInfo()` is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Debug/TraceableAuthenticatorManagerListener.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{PhpArray, Value};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;

use crate::firewall::AuthenticatorManagerListener;
use crate::firewall::firewall_listener_interface::FirewallListenerInterface;

/// `TraceableAuthenticatorManagerListener::class`.
pub const TRACEABLE_AUTHENTICATOR_MANAGER_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Debug\\TraceableAuthenticatorManagerListener";

const AUTHENTICATORS: &str = "_security_authenticators";
const SKIPPED_AUTHENTICATORS: &str = "_security_skipped_authenticators";

/// `final class TraceableAuthenticatorManagerListener extends
/// AbstractListener implements ResetInterface`.
pub struct TraceableAuthenticatorManagerListener {
    authentication_manager_listener: Arc<AuthenticatorManagerListener>,
    authenticators: Mutex<Vec<Value>>,
}

/// `foreach ($value as $authenticator)` over a request attribute.
fn values(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(array) => array.values().cloned().collect(),
        _ => Vec::new(),
    }
}

impl TraceableAuthenticatorManagerListener {
    /// `new TraceableAuthenticatorManagerListener($authenticationManagerListener)`.
    pub fn new(authentication_manager_listener: Arc<AuthenticatorManagerListener>) -> Self {
        Self {
            authentication_manager_listener,
            authenticators: Mutex::new(Vec::new()),
        }
    }

    /// `getAuthenticatorManagerListener()`.
    pub fn get_authenticator_manager_listener(&self) -> &Arc<AuthenticatorManagerListener> {
        &self.authentication_manager_listener
    }

    /// The authenticators collected so far (the skipped ones and the
    /// supported ones of each request).
    pub fn get_authenticators(&self) -> Vec<Value> {
        self.authenticators
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.authenticators
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

impl FirewallListenerInterface for TraceableAuthenticatorManagerListener {
    fn class(&self) -> &'static str {
        TRACEABLE_AUTHENTICATOR_MANAGER_LISTENER
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        let supports = self.authentication_manager_listener.supports(request)?;

        let (skipped, supported) = request.with(|r| {
            (
                values(&r.attributes().get(SKIPPED_AUTHENTICATORS, Value::Null)),
                values(&r.attributes().get(AUTHENTICATORS, Value::Null)),
            )
        });
        let mut authenticators = self
            .authenticators
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        authenticators.extend(skipped);
        authenticators.extend(supported.iter().cloned());
        drop(authenticators);

        request.with_mut(|r| {
            r.attributes_mut()
                .set(AUTHENTICATORS, Value::Array(PhpArray::list(supported)));
        });

        Ok(supports)
    }

    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        self.authentication_manager_listener.authenticate(event)
    }
}
