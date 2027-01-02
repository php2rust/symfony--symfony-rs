//! Port of Symfony\Component\Security\Http\Event\AuthenticationTokenCreatedEvent.php:
//! dispatched once the authenticator created the token; a listener can
//! replace the token.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Event/AuthenticationTokenCreatedEvent.php

use symfony_event_dispatcher::{Event, EventObject};
use symfony_security_core::authentication::token::TokenRef;

use crate::authenticator::passport::Passport;

/// `class AuthenticationTokenCreatedEvent extends Event`.
#[derive(Clone)]
pub struct AuthenticationTokenCreatedEvent {
    parent: Event,
    token: TokenRef,
    passport: Passport,
}

impl AuthenticationTokenCreatedEvent {
    /// `AuthenticationTokenCreatedEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Http\\Event\\AuthenticationTokenCreatedEvent";

    /// `new AuthenticationTokenCreatedEvent($token, $passport)`.
    pub fn new(token: TokenRef, passport: Passport) -> Self {
        Self {
            parent: Event::new(),
            token,
            passport,
        }
    }

    /// `getAuthenticatedToken()`.
    pub fn get_authenticated_token(&self) -> &TokenRef {
        &self.token
    }

    /// `setAuthenticatedToken($authenticatedToken)`.
    pub fn set_authenticated_token(&mut self, authenticated_token: TokenRef) {
        self.token = authenticated_token;
    }

    /// `getPassport()`.
    pub fn get_passport(&mut self) -> &mut Passport {
        &mut self.passport
    }

    /// The token and the passport, once the event was dispatched.
    pub fn into_parts(self) -> (TokenRef, Passport) {
        (self.token, self.passport)
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.parent.stop_propagation();
    }
}

impl EventObject for AuthenticationTokenCreatedEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.parent.is_propagation_stopped()
    }
}
