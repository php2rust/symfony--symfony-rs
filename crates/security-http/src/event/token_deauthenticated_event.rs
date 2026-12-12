//! Port of Symfony\Component\Security\Http\Event\TokenDeauthenticatedEvent.php:
//! dispatched when the current security token is deauthenticated when
//! trying to reference the token (the user changed or could not be
//! refreshed).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Event/TokenDeauthenticatedEvent.php

use std::sync::atomic::{AtomicBool, Ordering};

use symfony_event_dispatcher::EventObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::authentication::token::TokenRef;

/// `TokenDeauthenticatedEvent`.
pub struct TokenDeauthenticatedEvent {
    original_token: TokenRef,
    request: RequestHandle,
    propagation_stopped: AtomicBool,
}

impl TokenDeauthenticatedEvent {
    /// `TokenDeauthenticatedEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Http\\Event\\TokenDeauthenticatedEvent";

    /// `new TokenDeauthenticatedEvent($originalToken, $request)`.
    pub fn new(original_token: TokenRef, request: RequestHandle) -> Self {
        Self {
            original_token,
            request,
            propagation_stopped: AtomicBool::new(false),
        }
    }

    /// `getOriginalToken()`.
    pub fn get_original_token(&self) -> &TokenRef {
        &self.original_token
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&self) {
        self.propagation_stopped.store(true, Ordering::SeqCst);
    }

    /// `getRequest()`.
    pub fn get_request(&self) -> &RequestHandle {
        &self.request
    }
}

impl EventObject for TokenDeauthenticatedEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.propagation_stopped.load(Ordering::SeqCst)
    }
}
