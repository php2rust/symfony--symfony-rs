//! Port of Symfony\Component\Security\Http\Authenticator\Debug\TraceableAuthenticatorManagerListener.php:
//! decorates the authenticator manager listener to collect the
//! authenticators of the request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Debug/TraceableAuthenticatorManagerListener.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;

use super::traceable_authenticator::{TraceableAuthenticator, TraceableAuthenticatorInfo};
use crate::authentication::authenticator_manager::{AuthenticatorInterface, AuthenticatorObject};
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
    authenticators: Mutex<Vec<Arc<TraceableAuthenticator>>>,
}

/// `foreach ($value as $authenticator)` over a request attribute, each
/// authenticator as a `TraceableAuthenticator` (`$authenticator
/// instanceof TraceableAuthenticator ? $authenticator : new
/// TraceableAuthenticator($authenticator)`). A value that is no
/// authenticator is left out.
fn traceable_authenticators(value: &Value) -> Vec<Arc<TraceableAuthenticator>> {
    let Value::Array(array) = value else {
        return Vec::new();
    };
    array
        .values()
        .filter_map(AuthenticatorObject::of)
        .map(|authenticator| {
            Arc::clone(&authenticator)
                .traceable()
                .unwrap_or_else(|| Arc::new(TraceableAuthenticator::new(authenticator)))
        })
        .collect()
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

    /// `getAuthenticatorsInfo()`.
    pub fn get_authenticators_info(&self) -> Vec<TraceableAuthenticatorInfo> {
        self.authenticators
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|authenticator| authenticator.get_info())
            .collect()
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
                traceable_authenticators(&r.attributes().get(SKIPPED_AUTHENTICATORS, Value::Null)),
                traceable_authenticators(&r.attributes().get(AUTHENTICATORS, Value::Null)),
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
            r.attributes_mut().set(
                AUTHENTICATORS,
                Value::Array(PhpArray::list(supported.into_iter().map(|authenticator| {
                    AuthenticatorObject::value(&(authenticator as Arc<dyn AuthenticatorInterface>))
                }))),
            );
        });

        Ok(supports)
    }

    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        self.authentication_manager_listener.authenticate(event)
    }
}
