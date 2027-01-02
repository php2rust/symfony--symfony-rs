//! Port of Symfony\Component\Security\Http\Event\LoginFailureEvent.php:
//! dispatched after an authentication failed. A listener can change the
//! response, which is the authenticator's `onAuthenticationFailure()`
//! response at first.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Event/LoginFailureEvent.php

use std::sync::Arc;

use symfony_event_dispatcher::{Event, EventObject};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_security_core::Error;

use crate::authentication::authenticator_manager::{AuthenticatorInterface, undecorated};
use crate::authenticator::passport::Passport;

/// `class LoginFailureEvent extends Event`.
#[derive(Clone)]
pub struct LoginFailureEvent {
    parent: Event,
    exception: Error,
    authenticator: Arc<dyn AuthenticatorInterface>,
    request: RequestHandle,
    response: Option<ResponseHandle>,
    firewall_name: String,
    passport: Option<Passport>,
}

impl LoginFailureEvent {
    /// `LoginFailureEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Security\\Http\\Event\\LoginFailureEvent";

    /// `new LoginFailureEvent($exception, $authenticator, $request,
    /// $response, $firewallName, $passport)`.
    pub fn new(
        exception: Error,
        authenticator: Arc<dyn AuthenticatorInterface>,
        request: RequestHandle,
        response: Option<ResponseHandle>,
        firewall_name: impl Into<String>,
        passport: Option<Passport>,
    ) -> Self {
        Self {
            parent: Event::new(),
            exception,
            authenticator,
            request,
            response,
            firewall_name: firewall_name.into(),
            passport,
        }
    }

    /// `getException()`.
    pub fn get_exception(&self) -> &Error {
        &self.exception
    }

    /// `getAuthenticator()`: the authenticator, the decorated one of a
    /// `TraceableAuthenticator`.
    pub fn get_authenticator(&self) -> Arc<dyn AuthenticatorInterface> {
        undecorated(&self.authenticator)
    }

    /// `getFirewallName()`.
    pub fn get_firewall_name(&self) -> &str {
        &self.firewall_name
    }

    /// `getRequest()`.
    pub fn get_request(&self) -> &RequestHandle {
        &self.request
    }

    /// `setResponse($response)`.
    pub fn set_response(&mut self, response: Option<ResponseHandle>) {
        self.response = response;
    }

    /// `getResponse()`.
    pub fn get_response(&self) -> Option<&ResponseHandle> {
        self.response.as_ref()
    }

    /// The response, once the event was dispatched.
    pub fn into_response(self) -> Option<ResponseHandle> {
        self.response
    }

    /// `getPassport()`.
    pub fn get_passport(&mut self) -> Option<&mut Passport> {
        self.passport.as_mut()
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.parent.stop_propagation();
    }
}

impl EventObject for LoginFailureEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.parent.is_propagation_stopped()
    }
}
