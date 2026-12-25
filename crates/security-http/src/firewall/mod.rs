//! Port of Symfony\Component\Security\Http\Firewall.php: the main
//! request's security, through the listeners the firewall map gives for
//! it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall.php

pub mod access_listener;
pub mod authenticator_manager_listener;
pub mod channel_listener;
pub mod context_listener;
pub mod exception_listener;
pub mod firewall_listener_interface;
pub mod logout_listener;
pub mod switch_user_listener;

use std::sync::{Arc, Mutex, PoisonError};

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::{FinishRequestEvent, RequestEvent};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::KernelEvents;

pub use crate::firewall::access_listener::AccessListener;
pub use crate::firewall::authenticator_manager_listener::AuthenticatorManagerListener;
pub use crate::firewall::channel_listener::ChannelListener;
pub use crate::firewall::context_listener::ContextListener;
pub use crate::firewall::exception_listener::{ExceptionListener, ExceptionListenerOptions};
pub use crate::firewall::firewall_listener_interface::FirewallListenerInterface;
pub use crate::firewall::logout_listener::{LogoutListener, LogoutOptions};
pub use crate::firewall::switch_user_listener::SwitchUserListener;
use crate::firewall_map::{FirewallMapInterface, RegisteredListener};

/// A `callListeners($event, $listeners)` method.
pub type CallListeners<'a> =
    dyn Fn(&mut RequestEvent, &[Arc<dyn FirewallListenerInterface>]) -> Result<(), Throwable> + 'a;

/// `Firewall::class`.
pub const FIREWALL: &str = "Symfony\\Component\\Security\\Http\\Firewall";

/// `class Firewall`.
pub struct Firewall {
    map: Arc<dyn FirewallMapInterface>,
    dispatcher: Arc<dyn EventDispatcherInterface>,
    /// `SplObjectStorage<Request, ExceptionListener>`.
    exception_listeners: Mutex<Vec<(RequestHandle, Arc<dyn RegisteredListener>)>>,
}

impl Firewall {
    /// `new Firewall($map, $dispatcher)`.
    pub fn new(
        map: Arc<dyn FirewallMapInterface>,
        dispatcher: Arc<dyn EventDispatcherInterface>,
    ) -> Self {
        Self {
            map,
            dispatcher,
            exception_listeners: Mutex::new(Vec::new()),
        }
    }

    /// `onKernelRequest($event)`: registers the firewall's exception
    /// listener and calls its authentication listeners, the logout
    /// listener at its priority, until one sets a response.
    ///
    /// # Errors
    ///
    /// What the map or a listener throws.
    pub fn on_kernel_request(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        self.on_kernel_request_with(event, &Self::call_listeners)
    }

    /// `onKernelRequest($event)` with a subclass's `callListeners()`.
    ///
    /// # Errors
    ///
    /// What the map or `call_listeners` throws.
    pub fn on_kernel_request_with(
        &self,
        event: &mut RequestEvent,
        call_listeners: &CallListeners<'_>,
    ) -> Result<(), Throwable> {
        if !event.is_main_request() {
            return Ok(());
        }

        // register listeners for this firewall
        let listeners = self.map.get_listeners(event.get_request())?;

        if let Some(exception_listener) = &listeners.exception {
            self.exception_listeners
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((event.get_request().clone(), Arc::clone(exception_listener)));
            exception_listener.register(&*self.dispatcher)?;
        }

        // Authentication listeners are pre-sorted by SortFirewallListenersPass
        let mut logout_listener = listeners.logout;
        let mut ordered: Vec<Arc<dyn FirewallListenerInterface>> = Vec::new();
        for listener in listeners.authentication {
            // Yielding the LogoutListener at the correct position
            if let Some(logout) =
                logout_listener.take_if(|logout| listener.get_priority() < logout.get_priority())
            {
                ordered.push(logout);
            }

            ordered.push(listener);
        }

        // When LogoutListener has the lowest priority of all listeners
        ordered.extend(logout_listener);

        call_listeners(event, &ordered)
    }

    /// `onKernelFinishRequest($event)`: unregisters the request's
    /// exception listener.
    ///
    /// # Errors
    ///
    /// What the exception listener throws.
    pub fn on_kernel_finish_request(&self, event: &FinishRequestEvent) -> Result<(), Throwable> {
        let request = event.get_request();
        let listener = {
            let mut listeners = self
                .exception_listeners
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            listeners
                .iter()
                .position(|(r, _)| r.same(request))
                .map(|at| listeners.remove(at).1)
        };

        match listener {
            Some(listener) => listener.unregister(&*self.dispatcher),
            None => Ok(()),
        }
    }

    /// `reset()` of `ResetInterface`: unregisters the exception listeners
    /// of the requests that did not finish.
    ///
    /// # Errors
    ///
    /// What an exception listener throws.
    pub fn reset(&self) -> Result<(), Throwable> {
        let listeners = std::mem::take(
            &mut *self
                .exception_listeners
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        for (_, listener) in listeners {
            listener.unregister(&*self.dispatcher)?;
        }

        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                KernelEvents::REQUEST,
                Subscription::Prioritized("onKernelRequest", 8),
            ),
            (
                KernelEvents::FINISH_REQUEST,
                Subscription::Method("onKernelFinishRequest"),
            ),
        ]
    }

    /// `callListeners($event, $listeners)`.
    ///
    /// # Errors
    ///
    /// What a listener throws.
    pub fn call_listeners(
        event: &mut RequestEvent,
        listeners: &[Arc<dyn FirewallListenerInterface>],
    ) -> Result<(), Throwable> {
        for listener in listeners {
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

impl Callable for Firewall {
    fn class(&self) -> &'static str {
        FIREWALL
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let result = match method {
            "onKernelRequest" => match event.downcast_mut::<RequestEvent>() {
                Some(event) => self.on_kernel_request(event),
                None => Err(type_error(method, RequestEvent::CLASS)),
            },
            "onKernelFinishRequest" => match event.downcast_ref::<FinishRequestEvent>() {
                Some(event) => self.on_kernel_finish_request(event),
                None => Err(type_error(method, FinishRequestEvent::CLASS)),
            },
            other => return Err(UndefinedMethod::error(FIREWALL, other)),
        };
        result.map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

impl EventSubscriber for Firewall {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}

fn type_error(method: &str, class: &str) -> Throwable {
    PhpException::new(
        PhpClass::TypeError,
        format!("{FIREWALL}::{method}(): Argument #1 ($event) must be of type {class}"),
    )
    .throwable()
}
