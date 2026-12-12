//! Port of Symfony\Bundle\SecurityBundle\Debug\WrappedLazyListener.php:
//! wraps a firewall listener to keep its response and how long it ran.
//!
//! The stub of `getInfo()` is the listener's class name, which is what
//! the string form of upstream's `ClassStub` gives. `__call()` (calls to
//! the listener's other methods) is not ported: use
//! [`WrappedLazyListener::listener`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Debug/WrappedLazyListener.php

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_security_core::Error;
use symfony_security_http::authenticator::debug::TraceableAuthenticatorManagerListener;
use symfony_security_http::firewall::FirewallListenerInterface;

/// `WrappedLazyListener::class`.
pub const WRAPPED_LAZY_LISTENER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Debug\\WrappedLazyListener";

/// `getInfo()`.
#[derive(Clone)]
pub struct ListenerInfo {
    /// `'response'`.
    pub response: Option<ResponseHandle>,
    /// `'time'`: in seconds.
    pub time: Option<f64>,
    /// `'stub'`: the listener's class.
    pub stub: String,
}

#[derive(Default)]
struct State {
    response: Option<ResponseHandle>,
    time: Option<f64>,
}

/// `final class WrappedLazyListener extends AbstractListener`.
pub struct WrappedLazyListener {
    listener: Arc<dyn FirewallListenerInterface>,
    state: Mutex<State>,
}

impl WrappedLazyListener {
    /// `new WrappedLazyListener($listener)`.
    pub fn new(listener: Arc<dyn FirewallListenerInterface>) -> Self {
        Self {
            listener,
            state: Mutex::new(State::default()),
        }
    }

    /// The wrapped listener.
    pub fn listener(&self) -> &Arc<dyn FirewallListenerInterface> {
        &self.listener
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getInfo()`.
    pub fn get_info(&self) -> ListenerInfo {
        let stub = match self
            .listener
            .downcast_ref::<TraceableAuthenticatorManagerListener>()
        {
            Some(listener) => {
                FirewallListenerInterface::class(&**listener.get_authenticator_manager_listener())
            }
            None => self.listener.class(),
        };
        let state = self.state();
        ListenerInfo {
            response: state.response.clone(),
            time: state.time,
            stub: stub.to_owned(),
        }
    }
}

impl FirewallListenerInterface for WrappedLazyListener {
    fn class(&self) -> &'static str {
        WRAPPED_LAZY_LISTENER
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        self.listener.supports(request)
    }

    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        let start_time = Instant::now();
        let result = self.listener.authenticate(event);
        self.state().time = Some(start_time.elapsed().as_secs_f64());

        if let Err(e) = result {
            if let Some(response) = e.downcast_ref::<Error>().and_then(Error::lazy_response_of) {
                self.state().response = Some(response.clone());
            }
            return Err(e);
        }

        self.state().response = event.get_response().cloned();

        Ok(())
    }
}
