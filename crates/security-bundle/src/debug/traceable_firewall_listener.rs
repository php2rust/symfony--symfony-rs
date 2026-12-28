//! Port of Symfony\Bundle\SecurityBundle\Debug\TraceableFirewallListener.php:
//! the firewall of a debug kernel, which wraps each listener to collect
//! what it did.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Debug/TraceableFirewallListener.php

use std::sync::{Arc, Mutex, PoisonError};

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_kernel::event::{ExceptionEvent, FinishRequestEvent, RequestEvent};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_security_http::authenticator::debug::TraceableAuthenticatorManagerListener;
use symfony_security_http::authenticator::debug::traceable_authenticator::TraceableAuthenticatorInfo;
use symfony_security_http::firewall::FirewallListenerInterface;
use symfony_security_http::firewall::firewall_listener_interface::downcast;
use symfony_security_http::logout::LogoutUrlGenerator;

use super::wrapped_lazy_listener::{ListenerInfo, WrappedLazyListener};
use crate::event_listener::FirewallListener;
use crate::event_listener::firewall_listener::Map;
use crate::security::LazyFirewallContext;
use crate::security::firewall_context::FirewallContextInterface;

/// `TraceableFirewallListener::class`.
pub const TRACEABLE_FIREWALL_LISTENER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Debug\\TraceableFirewallListener";

#[derive(Default)]
struct State {
    wrapped_listeners: Vec<Arc<WrappedLazyListener>>,
    authenticator_manager_listener: Option<Arc<TraceableAuthenticatorManagerListener>>,
}

/// `final class TraceableFirewallListener extends FirewallListener
/// implements ResetInterface`.
pub struct TraceableFirewallListener {
    parent: FirewallListener,
    state: Mutex<State>,
}

impl TraceableFirewallListener {
    /// `new TraceableFirewallListener($map, $logoutUrlGenerator)`.
    pub fn new(map: Map, logout_url_generator: Arc<LogoutUrlGenerator>) -> Self {
        Self::around(FirewallListener::new(map, logout_url_generator))
    }

    /// The constructor's signature before 8.2, see
    /// [`FirewallListener::with_dispatcher`].
    pub fn with_dispatcher(
        map: Map,
        dispatcher: Arc<dyn EventDispatcherInterface>,
        logout_url_generator: Arc<LogoutUrlGenerator>,
    ) -> Self {
        Self::around(FirewallListener::with_dispatcher(
            map,
            dispatcher,
            logout_url_generator,
        ))
    }

    fn around(parent: FirewallListener) -> Self {
        Self {
            parent,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getWrappedListeners()`.
    pub fn get_wrapped_listeners(&self) -> Vec<ListenerInfo> {
        self.state()
            .wrapped_listeners
            .iter()
            .map(|listener| listener.get_info())
            .collect()
    }

    /// `getAuthenticatorsInfo()`.
    pub fn get_authenticators_info(&self) -> Vec<TraceableAuthenticatorInfo> {
        self.state()
            .authenticator_manager_listener
            .as_ref()
            .map_or_default(|listener| listener.get_authenticators_info())
    }

    /// The listener `getAuthenticatorsInfo()` asks.
    pub fn get_authenticator_manager_listener(
        &self,
    ) -> Option<Arc<TraceableAuthenticatorManagerListener>> {
        self.state().authenticator_manager_listener.clone()
    }

    /// `reset()`.
    pub fn reset(&self) {
        *self.state() = State::default();

        self.parent.reset();
    }

    /// `configureLogoutUrlGenerator($event)`: the parent's.
    ///
    /// # Errors
    ///
    /// What the firewall map throws.
    pub fn configure_logout_url_generator(&self, event: &RequestEvent) -> Result<(), Throwable> {
        self.parent.configure_logout_url_generator(event)
    }

    /// `onKernelRequest($event)`: the parent's, with this class's
    /// `callListeners()`.
    ///
    /// # Errors
    ///
    /// What the firewall or a listener throws.
    pub fn on_kernel_request(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        self.parent
            .on_kernel_request_with(event, &|event, listeners| {
                self.call_listeners(event, listeners)
            })
    }

    /// `onKernelException($event)`: the parent's.
    ///
    /// # Errors
    ///
    /// What an exception listener throws.
    pub fn on_kernel_exception(&self, event: &mut ExceptionEvent) -> Result<(), Throwable> {
        self.parent.on_kernel_exception(event)
    }

    /// `onKernelFinishRequest($event)`: the parent's.
    pub fn on_kernel_finish_request(&self, event: &FinishRequestEvent) {
        self.parent.on_kernel_finish_request(event);
    }

    /// `callListeners($event, $listeners)`.
    fn call_listeners(
        &self,
        event: &mut RequestEvent,
        listeners: &[Arc<dyn FirewallListenerInterface>],
    ) -> Result<(), Throwable> {
        let mut request_listeners: Vec<Arc<dyn FirewallListenerInterface>> = Vec::new();
        let mut contexts = WrappedContexts::default();
        for listener in listeners {
            if let Some(context) = downcast::<LazyFirewallContext>(listener) {
                let context_listeners = context.parent().get_listeners()?;
                let mut context_wrapped_listeners = Vec::new();
                let mut context_authenticator_manager_listener = None;
                for listener in &context_listeners {
                    if context_authenticator_manager_listener.is_none() {
                        context_authenticator_manager_listener =
                            downcast::<TraceableAuthenticatorManagerListener>(listener);
                    }
                    context_wrapped_listeners
                        .push(Arc::new(WrappedLazyListener::new(Arc::clone(listener))));
                }
                context.parent().set_listeners(
                    context_wrapped_listeners
                        .iter()
                        .map(|l| Arc::clone(l) as Arc<dyn FirewallListenerInterface>)
                        .collect(),
                );
                let mut state = self.state();
                if state.authenticator_manager_listener.is_none() {
                    state.authenticator_manager_listener = context_authenticator_manager_listener;
                }
                state.wrapped_listeners.extend(context_wrapped_listeners);
                drop(state);
                contexts.0.push((context, context_listeners));
                request_listeners.push(Arc::clone(listener));
            } else {
                let mut state = self.state();
                if state.authenticator_manager_listener.is_none() {
                    state.authenticator_manager_listener =
                        downcast::<TraceableAuthenticatorManagerListener>(listener);
                }
                let wrapped_listener = Arc::new(WrappedLazyListener::new(Arc::clone(listener)));
                state.wrapped_listeners.push(Arc::clone(&wrapped_listener));
                drop(state);
                request_listeners.push(wrapped_listener);
            }
        }

        for listener in &request_listeners {
            if listener.supports(event.get_request())? == Some(false) {
                continue;
            }

            listener.authenticate(event)?;

            if event.has_response() {
                break;
            }
        }

        Ok(())
    }
}

/// The lazy contexts of a request with the listeners they had. They outlive
/// the request: dropping this puts their listeners back (upstream's
/// `finally`), so that the next request does not wrap the wrapped ones.
/// Listeners that run lazily keep their wrapper: the contexts captured them
/// when they were called.
#[derive(Default)]
struct WrappedContexts(Vec<(Arc<LazyFirewallContext>, ContextListeners)>);

/// `$contextListeners`: the listeners of a context, not wrapped.
type ContextListeners = Vec<Arc<dyn FirewallListenerInterface>>;

impl Drop for WrappedContexts {
    fn drop(&mut self) {
        for (context, listeners) in self.0.drain(..) {
            context.parent().set_listeners(listeners);
        }
    }
}

fn type_error(method: &str, class: &str) -> symfony_event_dispatcher::Throwable {
    Box::new(
        PhpException::new(
            PhpClass::TypeError,
            format!(
                "{TRACEABLE_FIREWALL_LISTENER}::{method}(): Argument #1 ($event) must be of type {class}"
            ),
        )
        .throwable(),
    )
}

impl Callable for TraceableFirewallListener {
    fn class(&self) -> &'static str {
        TRACEABLE_FIREWALL_LISTENER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let result = match method {
            "configureLogoutUrlGenerator" => match event.downcast_ref::<RequestEvent>() {
                Some(event) => self.configure_logout_url_generator(event),
                None => return Err(type_error(method, RequestEvent::CLASS)),
            },
            "onKernelRequest" => match event.downcast_mut::<RequestEvent>() {
                Some(event) => self.on_kernel_request(event),
                None => return Err(type_error(method, RequestEvent::CLASS)),
            },
            "onKernelException" => match event.downcast_mut::<ExceptionEvent>() {
                Some(event) => self.on_kernel_exception(event),
                None => return Err(type_error(method, ExceptionEvent::CLASS)),
            },
            "onKernelFinishRequest" => match event.downcast_ref::<FinishRequestEvent>() {
                Some(event) => {
                    self.on_kernel_finish_request(event);
                    Ok(())
                }
                None => return Err(type_error(method, FinishRequestEvent::CLASS)),
            },
            other => return Err(UndefinedMethod::error(TRACEABLE_FIREWALL_LISTENER, other)),
        };
        result.map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

impl EventSubscriber for TraceableFirewallListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        FirewallListener::get_subscribed_events()
    }
}
