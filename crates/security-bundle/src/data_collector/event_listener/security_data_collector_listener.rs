//! Port of Symfony\Bundle\SecurityBundle\DataCollector\EventListener\SecurityDataCollectorListener.php:
//! feeds the data collector with the deauthentication information of
//! `TokenDeauthenticatedEvent`, which keeps profiler-specific plumbing out
//! of the production `ContextListener`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DataCollector/EventListener/SecurityDataCollectorListener.php

use std::sync::PoisonError;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_kernel::exception::{PhpClass, PhpException};
use symfony_http_kernel::profiler::Collector;
use symfony_security_http::event::TokenDeauthenticatedEvent;

use crate::data_collector::SecurityDataCollector;

/// `class SecurityDataCollectorListener implements
/// EventSubscriberInterface`.
pub struct SecurityDataCollectorListener {
    data_collector: Collector,
}

impl SecurityDataCollectorListener {
    /// `SecurityDataCollectorListener::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\SecurityBundle\\DataCollector\\EventListener\\SecurityDataCollectorListener";

    /// `new SecurityDataCollectorListener($dataCollector)`: the collector
    /// that the profiler shares, a [`SecurityDataCollector`].
    pub const fn new(data_collector: Collector) -> Self {
        Self { data_collector }
    }

    /// `onTokenDeauthenticated($event)`.
    pub fn on_token_deauthenticated(&self, event: &TokenDeauthenticatedEvent) {
        let mut collector = self
            .data_collector
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(collector) = collector
            .as_any_mut()
            .downcast_mut::<SecurityDataCollector>()
        {
            collector.collect_deauthentication(event);
        }
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            TokenDeauthenticatedEvent::CLASS,
            Subscription::Method("onTokenDeauthenticated"),
        )]
    }
}

impl Callable for SecurityDataCollectorListener {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        if method != "onTokenDeauthenticated" {
            return Err(UndefinedMethod::error(Self::CLASS, method));
        }
        let Some(event) = event.downcast_ref::<TokenDeauthenticatedEvent>() else {
            return Err(Box::new(
                PhpException::new(
                    PhpClass::TypeError,
                    format!(
                        "{}::onTokenDeauthenticated(): Argument #1 ($event) must be of type {}",
                        Self::CLASS,
                        TokenDeauthenticatedEvent::CLASS
                    ),
                )
                .throwable(),
            ));
        };
        self.on_token_deauthenticated(event);
        Ok(())
    }
}

impl EventSubscriber for SecurityDataCollectorListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
