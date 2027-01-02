//! Port of Symfony\Component\Security\Core\Event\AuthenticationEvent.php
//! and AuthenticationSuccessEvent.php: the event that holds the token of
//! an authentication, and its `AuthenticationEvents::AUTHENTICATION_SUCCESS`
//! child.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Event/AuthenticationEvent.php Event/AuthenticationSuccessEvent.php

use symfony_event_dispatcher_contracts::{Event, EventObject};

use crate::authentication::token::TokenRef;

/// `class AuthenticationEvent extends Event`.
#[derive(Clone)]
pub struct AuthenticationEvent {
    parent: Event,
    token: TokenRef,
}

impl AuthenticationEvent {
    /// `AuthenticationEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Core\\Event\\AuthenticationEvent";

    /// `new AuthenticationEvent($token)`.
    pub fn new(token: TokenRef) -> Self {
        Self {
            parent: Event::new(),
            token,
        }
    }

    /// `getAuthenticationToken()`.
    pub fn get_authentication_token(&self) -> &TokenRef {
        &self.token
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.parent.stop_propagation();
    }
}

impl EventObject for AuthenticationEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.parent.is_propagation_stopped()
    }
}

/// `final class AuthenticationSuccessEvent extends AuthenticationEvent`.
#[derive(Clone)]
pub struct AuthenticationSuccessEvent {
    parent: AuthenticationEvent,
}

impl AuthenticationSuccessEvent {
    /// `AuthenticationSuccessEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Core\\Event\\AuthenticationSuccessEvent";

    /// `new AuthenticationSuccessEvent($token)`.
    pub fn new(token: TokenRef) -> Self {
        Self {
            parent: AuthenticationEvent::new(token),
        }
    }

    /// `getAuthenticationToken()`.
    pub fn get_authentication_token(&self) -> &TokenRef {
        self.parent.get_authentication_token()
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.parent.stop_propagation();
    }
}

impl EventObject for AuthenticationSuccessEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.parent.is_propagation_stopped()
    }
}
