//! Port of Symfony\Component\Security\Http\Event\InteractiveLoginEvent.php:
//! dispatched as `SecurityEvents::INTERACTIVE_LOGIN` after a user logged
//! in actively (a login form, not a session or HTTP basic).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Event/InteractiveLoginEvent.php

use symfony_event_dispatcher::{Event, EventObject};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::authentication::token::TokenRef;

/// `final class InteractiveLoginEvent extends Event`.
#[derive(Clone)]
pub struct InteractiveLoginEvent {
    parent: Event,
    request: RequestHandle,
    authentication_token: TokenRef,
}

impl InteractiveLoginEvent {
    /// `InteractiveLoginEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Http\\Event\\InteractiveLoginEvent";

    /// `new InteractiveLoginEvent($request, $authenticationToken)`.
    pub fn new(request: RequestHandle, authentication_token: TokenRef) -> Self {
        Self {
            parent: Event::new(),
            request,
            authentication_token,
        }
    }

    /// `getRequest()`.
    pub fn get_request(&self) -> &RequestHandle {
        &self.request
    }

    /// `getAuthenticationToken()`.
    pub fn get_authentication_token(&self) -> &TokenRef {
        &self.authentication_token
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.parent.stop_propagation();
    }
}

impl EventObject for InteractiveLoginEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.parent.is_propagation_stopped()
    }
}
