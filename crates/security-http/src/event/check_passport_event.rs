//! Port of Symfony\Component\Security\Http\Event\CheckPassportEvent.php:
//! dispatched to check the passport (credentials, CSRF token, the user's
//! status) before a token is created for it.
//!
//! The event owns the passport while it is dispatched; the authenticator
//! manager takes it back with [`CheckPassportEvent::into_passport`]. Its
//! badges are shared, so a listener that resolves one resolves it in the
//! passport too.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Event/CheckPassportEvent.php

use std::sync::Arc;

use symfony_event_dispatcher::{Event, EventObject};

use crate::authentication::authenticator_manager::{AuthenticatorInterface, undecorated};
use crate::authenticator::passport::Passport;

/// `class CheckPassportEvent extends Event`.
#[derive(Clone)]
pub struct CheckPassportEvent {
    parent: Event,
    authenticator: Arc<dyn AuthenticatorInterface>,
    passport: Passport,
}

impl CheckPassportEvent {
    /// `CheckPassportEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Security\\Http\\Event\\CheckPassportEvent";

    /// `new CheckPassportEvent($authenticator, $passport)`.
    pub fn new(authenticator: Arc<dyn AuthenticatorInterface>, passport: Passport) -> Self {
        Self {
            parent: Event::new(),
            authenticator,
            passport,
        }
    }

    /// `getAuthenticator()`: the authenticator, the decorated one of a
    /// `TraceableAuthenticator`.
    pub fn get_authenticator(&self) -> Arc<dyn AuthenticatorInterface> {
        undecorated(&self.authenticator)
    }

    /// `getPassport()`.
    pub fn get_passport(&mut self) -> &mut Passport {
        &mut self.passport
    }

    /// The passport, once the event was dispatched.
    pub fn into_passport(self) -> Passport {
        self.passport
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.parent.stop_propagation();
    }
}

impl EventObject for CheckPassportEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.parent.is_propagation_stopped()
    }
}
