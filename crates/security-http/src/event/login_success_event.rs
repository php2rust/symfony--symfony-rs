//! Port of Symfony\Component\Security\Http\Event\LoginSuccessEvent.php:
//! dispatched after the authentication and the token were accepted. A
//! listener can change the response, which is the authenticator's
//! `onAuthenticationSuccess()` response at first.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Event/LoginSuccessEvent.php

use std::sync::Arc;

use symfony_event_dispatcher::{Event, EventObject};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::user::UserRef;

use crate::authentication::authenticator_manager::{AuthenticatorInterface, undecorated};
use crate::authenticator::passport::Passport;

/// `class LoginSuccessEvent extends Event`.
pub struct LoginSuccessEvent {
    parent: Event,
    authenticator: Arc<dyn AuthenticatorInterface>,
    passport: Passport,
    authenticated_token: TokenRef,
    request: RequestHandle,
    response: Option<ResponseHandle>,
    firewall_name: String,
    previous_token: Option<TokenRef>,
}

impl LoginSuccessEvent {
    /// `LoginSuccessEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Security\\Http\\Event\\LoginSuccessEvent";

    /// `new LoginSuccessEvent($authenticator, $passport,
    /// $authenticatedToken, $request, $response, $firewallName,
    /// $previousToken)`.
    #[expect(
        clippy::too_many_arguments,
        reason = "the arguments of upstream's constructor"
    )]
    pub fn new(
        authenticator: Arc<dyn AuthenticatorInterface>,
        passport: Passport,
        authenticated_token: TokenRef,
        request: RequestHandle,
        response: Option<ResponseHandle>,
        firewall_name: impl Into<String>,
        previous_token: Option<TokenRef>,
    ) -> Self {
        Self {
            parent: Event::new(),
            authenticator,
            passport,
            authenticated_token,
            request,
            response,
            firewall_name: firewall_name.into(),
            previous_token,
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

    /// `getUser()`: the passport's user.
    ///
    /// # Errors
    ///
    /// What loading the user throws.
    pub fn get_user(&mut self) -> Result<UserRef, Error> {
        self.passport.get_user()
    }

    /// `getAuthenticatedToken()`.
    pub fn get_authenticated_token(&self) -> &TokenRef {
        &self.authenticated_token
    }

    /// `getPreviousToken()`.
    pub fn get_previous_token(&self) -> Option<&TokenRef> {
        self.previous_token.as_ref()
    }

    /// `getRequest()`.
    pub fn get_request(&self) -> &RequestHandle {
        &self.request
    }

    /// `getFirewallName()`.
    pub fn get_firewall_name(&self) -> &str {
        &self.firewall_name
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

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.parent.stop_propagation();
    }
}

impl EventObject for LoginSuccessEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.parent.is_propagation_stopped()
    }
}
