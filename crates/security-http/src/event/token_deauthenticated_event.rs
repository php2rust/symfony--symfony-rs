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
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;

/// `TokenDeauthenticatedEvent`.
pub struct TokenDeauthenticatedEvent {
    original_token: TokenRef,
    request: RequestHandle,
    reason: Option<String>,
    provider_classes: Vec<String>,
    exception: Option<Error>,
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
            reason: None,
            provider_classes: Vec::new(),
            exception: None,
            propagation_stopped: AtomicBool::new(false),
        }
    }

    /// `new TokenDeauthenticatedEvent($originalToken, $request, $reason,
    /// $providerClasses, $exception)`: a sentence that explains the
    /// deauthentication, the user providers that contributed to the
    /// decision, and the reason a listener of `CheckRefreshedUserEvent`
    /// gave to deauthenticate.
    #[must_use]
    pub fn with_reason(
        mut self,
        reason: Option<String>,
        provider_classes: Vec<String>,
        exception: Option<Error>,
    ) -> Self {
        self.reason = reason;
        self.provider_classes = provider_classes;
        self.exception = exception;
        self
    }

    /// `getReason()`: a sentence that explains why the token was
    /// deauthenticated, e.g. for display in the profiler.
    pub fn get_reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    /// `getProviderClasses()`: the classes of the user providers that
    /// detected a change in the user, or of the ones that could not find
    /// the user.
    pub fn get_provider_classes(&self) -> &[String] {
        &self.provider_classes
    }

    /// `getException()`: the reason a listener of `CheckRefreshedUserEvent`
    /// gave to deauthenticate the token, e.g. to tell the user why they
    /// were logged out on their next login attempt.
    pub fn get_exception(&self) -> Option<&Error> {
        self.exception.as_ref()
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

impl Clone for TokenDeauthenticatedEvent {
    fn clone(&self) -> Self {
        Self {
            original_token: self.original_token.clone(),
            request: self.request.clone(),
            reason: self.reason.clone(),
            provider_classes: self.provider_classes.clone(),
            exception: self.exception.clone(),
            propagation_stopped: AtomicBool::new(self.is_propagation_stopped()),
        }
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
