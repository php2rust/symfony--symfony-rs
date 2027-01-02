//! Port of Symfony\Component\Security\Http\Event\SwitchUserEvent.php:
//! the event of a switch to another user (or back to the original one).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Event/SwitchUserEvent.php

use std::sync::atomic::{AtomicBool, Ordering};

use symfony_event_dispatcher::EventObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::user::UserRef;

/// `final class SwitchUserEvent extends Event`.
pub struct SwitchUserEvent {
    request: RequestHandle,
    target_user: UserRef,
    token: Option<TokenRef>,
    propagation_stopped: AtomicBool,
}

impl SwitchUserEvent {
    /// `SwitchUserEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Security\\Http\\Event\\SwitchUserEvent";

    /// `new SwitchUserEvent($request, $targetUser, $token)`.
    pub fn new(request: RequestHandle, target_user: UserRef, token: Option<TokenRef>) -> Self {
        Self {
            request,
            target_user,
            token,
            propagation_stopped: AtomicBool::new(false),
        }
    }

    /// `getRequest()`.
    pub fn get_request(&self) -> &RequestHandle {
        &self.request
    }

    /// `getTargetUser()`.
    pub fn get_target_user(&self) -> &UserRef {
        &self.target_user
    }

    /// `getToken()`.
    pub fn get_token(&self) -> Option<&TokenRef> {
        self.token.as_ref()
    }

    /// `setToken($token)`.
    pub fn set_token(&mut self, token: TokenRef) {
        self.token = Some(token);
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&self) {
        self.propagation_stopped.store(true, Ordering::SeqCst);
    }
}

impl Clone for SwitchUserEvent {
    fn clone(&self) -> Self {
        Self {
            request: self.request.clone(),
            target_user: self.target_user.clone(),
            token: self.token.clone(),
            propagation_stopped: AtomicBool::new(self.is_propagation_stopped()),
        }
    }
}

impl EventObject for SwitchUserEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.propagation_stopped.load(Ordering::SeqCst)
    }
}
