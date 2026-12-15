//! Port of Symfony\Component\Security\Http\EventListener\RememberMeListener.php:
//! creates the remember-me cookie after a login with an enabled
//! `RememberMeBadge`, and clears it on failures and logouts.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/RememberMeListener.php

use std::sync::Arc;

use psr_log::{ContextValue, LoggerInterface};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_security_core::Error;

use super::listener_call::{event_as, thrown};
use crate::authenticator::passport::badge::{RememberMeBadge, remember_me_badge};
use crate::event::{LoginFailureEvent, LoginSuccessEvent, LogoutEvent, TokenDeauthenticatedEvent};
use crate::remember_me::RememberMeHandlerInterface;

/// `RememberMeListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\EventListener\\RememberMeListener";

/// `class RememberMeListener implements EventSubscriberInterface`.
pub struct RememberMeListener {
    remember_me_handler: Arc<dyn RememberMeHandlerInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl RememberMeListener {
    /// `new RememberMeListener($rememberMeHandler, $logger)`.
    pub fn new(
        remember_me_handler: Arc<dyn RememberMeHandlerInterface>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            remember_me_handler,
            logger,
        }
    }

    /// `onSuccessfulLogin($event)`.
    ///
    /// # Errors
    ///
    /// What the handler or loading the user throws.
    pub fn on_successful_login(&self, event: &mut LoginSuccessEvent) -> Result<(), Error> {
        let authenticator = event.get_authenticator();
        let Some(badge) = event
            .get_passport()
            .badge::<RememberMeBadge>(remember_me_badge::CLASS)
        else {
            if let Some(logger) = &self.logger {
                logger.debug(
                    "Remember me skipped: your authenticator does not support it.",
                    vec![(
                        "authenticator".to_owned(),
                        ContextValue::String(authenticator.class().to_owned()),
                    )],
                );
            }

            return Ok(());
        };

        // Make sure any old remember-me cookies are cancelled
        self.remember_me_handler.clear_remember_me_cookie()?;

        if !badge.is_enabled() {
            if let Some(logger) = &self.logger {
                logger.debug(
                    "Remember me skipped: the RememberMeBadge is not enabled.",
                    Vec::new(),
                );
            }

            return Ok(());
        }

        if let Some(logger) = &self.logger {
            logger.debug("Remember-me was requested; setting cookie.", Vec::new());
        }

        let user = event.get_user()?;
        self.remember_me_handler.create_remember_me_cookie(&user)
    }

    /// `clearCookie()`.
    ///
    /// # Errors
    ///
    /// What the handler throws.
    pub fn clear_cookie(&self) -> Result<(), Error> {
        self.remember_me_handler.clear_remember_me_cookie()
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                LoginSuccessEvent::CLASS,
                Subscription::Prioritized("onSuccessfulLogin", -64),
            ),
            (
                LoginFailureEvent::CLASS,
                Subscription::Method("clearCookie"),
            ),
            (LogoutEvent::CLASS, Subscription::Method("clearCookie")),
            (
                TokenDeauthenticatedEvent::CLASS,
                Subscription::Method("clearCookie"),
            ),
        ]
    }
}

impl Callable for RememberMeListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "onSuccessfulLogin" => self
                .on_successful_login(event_as(event, CLASS, method, LoginSuccessEvent::CLASS)?)
                .map_err(thrown),
            "clearCookie" => self.clear_cookie().map_err(thrown),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for RememberMeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
