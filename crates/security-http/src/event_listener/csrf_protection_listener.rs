//! Port of Symfony\Component\Security\Http\EventListener\CsrfProtectionListener.php:
//! checks the CSRF token of a passport's `CsrfTokenBadge`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/CsrfProtectionListener.php

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_security_core::Error;
use symfony_security_core::exception::Class;
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerRef};

use super::listener_call::{event_as, thrown};
use crate::authenticator::passport::badge::{BadgeInterface, CsrfTokenBadge, csrf_token_badge};
use crate::event::CheckPassportEvent;

/// `CsrfProtectionListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\EventListener\\CsrfProtectionListener";

/// `class CsrfProtectionListener implements EventSubscriberInterface`.
pub struct CsrfProtectionListener {
    csrf_token_manager: CsrfTokenManagerRef,
}

impl CsrfProtectionListener {
    /// `new CsrfProtectionListener($csrfTokenManager)`.
    pub fn new(csrf_token_manager: CsrfTokenManagerRef) -> Self {
        Self { csrf_token_manager }
    }

    /// `checkPassport($event)`.
    ///
    /// # Errors
    ///
    /// `InvalidCsrfTokenException` for an invalid token, or what the
    /// token manager throws.
    pub fn check_passport(&self, event: &mut CheckPassportEvent) -> Result<(), Error> {
        let passport = event.get_passport();
        let Some(badge) = passport.badge::<CsrfTokenBadge>(csrf_token_badge::CLASS) else {
            return Ok(());
        };
        if badge.is_resolved() {
            return Ok(());
        }

        let csrf_token = CsrfToken::new(badge.get_csrf_token_id(), badge.get_csrf_token());

        let valid = self
            .csrf_token_manager
            .is_token_valid(&csrf_token)
            .map_err(|e| Error::php("RuntimeException", e.to_string()))?;
        if !valid {
            return Err(Error::new(Class::InvalidCsrfToken, "Invalid CSRF token."));
        }

        badge.mark_resolved();
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            CheckPassportEvent::CLASS,
            Subscription::Prioritized("checkPassport", 512),
        )]
    }
}

impl Callable for CsrfProtectionListener {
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
            "checkPassport" => self
                .check_passport(event_as(event, CLASS, method, CheckPassportEvent::CLASS)?)
                .map_err(thrown),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for CsrfProtectionListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
