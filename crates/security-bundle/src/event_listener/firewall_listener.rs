//! Port of Symfony\Bundle\SecurityBundle\EventListener\FirewallListener.php:
//! the firewall, which also tells the logout URL generator the current
//! firewall.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle EventListener/FirewallListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_kernel::event::{ExceptionEvent, FinishRequestEvent, RequestEvent};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_security_http::Firewall;
use symfony_security_http::firewall::CallListeners;
use symfony_security_http::firewall_map::FirewallMapInterface;
use symfony_security_http::logout::LogoutUrlGenerator;

use crate::security::FirewallMap;

/// `FirewallListener::class`.
pub const FIREWALL_LISTENER: &str =
    "Symfony\\Bundle\\SecurityBundle\\EventListener\\FirewallListener";

/// The firewall map: `$this->map instanceof FirewallMap` when it is the
/// bundle's.
#[derive(Clone)]
pub enum Map {
    /// The bundle's `FirewallMap`.
    Bundle(Arc<FirewallMap>),
    /// Any other `FirewallMapInterface`.
    Other(Arc<dyn FirewallMapInterface>),
}

impl Map {
    fn as_interface(&self) -> Arc<dyn FirewallMapInterface> {
        match self {
            Self::Bundle(map) => Arc::clone(map) as Arc<dyn FirewallMapInterface>,
            Self::Other(map) => Arc::clone(map),
        }
    }
}

/// `class FirewallListener extends Firewall`.
pub struct FirewallListener {
    parent: Firewall,
    map: Map,
    logout_url_generator: Arc<LogoutUrlGenerator>,
}

impl FirewallListener {
    /// `new FirewallListener($map, $dispatcher, $logoutUrlGenerator)`, the
    /// signature before 8.2. The firewall does not use the dispatcher; to
    /// pass it is deprecated since Symfony 8.2.
    pub fn with_dispatcher(
        map: Map,
        _dispatcher: Arc<dyn EventDispatcherInterface>,
        logout_url_generator: Arc<LogoutUrlGenerator>,
    ) -> Self {
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/security-bundle",
            b"8.2",
            format!("Passing an event dispatcher to \"{FIREWALL_LISTENER}::__construct()\" is deprecated, the argument will be removed in 9.0.").as_bytes(),
        );
        Self::new(map, logout_url_generator)
    }

    /// `new FirewallListener($map, $logoutUrlGenerator)`.
    pub fn new(map: Map, logout_url_generator: Arc<LogoutUrlGenerator>) -> Self {
        Self {
            parent: Firewall::new(map.as_interface()),
            map,
            logout_url_generator,
        }
    }

    /// `configureLogoutUrlGenerator($event)`.
    ///
    /// # Errors
    ///
    /// What the firewall map throws.
    pub fn configure_logout_url_generator(&self, event: &RequestEvent) -> Result<(), Throwable> {
        if !event.is_main_request() {
            return Ok(());
        }

        if let Map::Bundle(map) = &self.map
            && let Some(config) = map.get_firewall_config(event.get_request())?
        {
            self.logout_url_generator
                .set_current_firewall(Some(config.get_name()), config.get_context());
        }

        Ok(())
    }

    /// `onKernelRequest($event)`: the parent's.
    ///
    /// # Errors
    ///
    /// What the firewall throws.
    pub fn on_kernel_request(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        self.parent.on_kernel_request(event)
    }

    /// `onKernelRequest($event)` with a subclass's `callListeners()`.
    ///
    /// # Errors
    ///
    /// What the firewall or `call_listeners` throws.
    pub fn on_kernel_request_with(
        &self,
        event: &mut RequestEvent,
        call_listeners: &CallListeners<'_>,
    ) -> Result<(), Throwable> {
        self.parent.on_kernel_request_with(event, call_listeners)
    }

    /// `onKernelException($event)`: the parent's.
    ///
    /// # Errors
    ///
    /// What an exception listener throws.
    pub fn on_kernel_exception(&self, event: &mut ExceptionEvent) -> Result<(), Throwable> {
        self.parent.on_kernel_exception(event)
    }

    /// `onKernelFinishRequest($event)`.
    pub fn on_kernel_finish_request(&self, event: &FinishRequestEvent) {
        if event.is_main_request() {
            self.logout_url_generator.set_current_firewall(None, None);
        }

        self.parent.on_kernel_finish_request(event);
    }

    /// `reset()`: the parent's.
    pub fn reset(&self) {
        self.parent.reset();
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                KernelEvents::REQUEST,
                Subscription::Methods(vec![
                    ("configureLogoutUrlGenerator", 8),
                    ("onKernelRequest", 8),
                ]),
            ),
            (
                KernelEvents::EXCEPTION,
                Subscription::Prioritized("onKernelException", 1),
            ),
            (
                KernelEvents::FINISH_REQUEST,
                Subscription::Method("onKernelFinishRequest"),
            ),
        ]
    }
}

fn type_error(method: &str, class: &str) -> symfony_event_dispatcher::Throwable {
    Box::new(
        PhpException::new(
            PhpClass::TypeError,
            format!(
                "{FIREWALL_LISTENER}::{method}(): Argument #1 ($event) must be of type {class}"
            ),
        )
        .throwable(),
    )
}

impl Callable for FirewallListener {
    fn class(&self) -> &'static str {
        FIREWALL_LISTENER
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
            other => return Err(UndefinedMethod::error(FIREWALL_LISTENER, other)),
        };
        result.map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

impl EventSubscriber for FirewallListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
