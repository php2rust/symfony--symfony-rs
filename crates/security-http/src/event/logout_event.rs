//! Port of Symfony\Component\Security\Http\Event\LogoutEvent.php:
//! dispatched by the logout listener; a listener sets the response.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Event/LogoutEvent.php

use symfony_event_dispatcher::{Event, EventObject};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_security_core::authentication::token::TokenRef;

/// `class LogoutEvent extends Event`.
#[derive(Clone)]
pub struct LogoutEvent {
    parent: Event,
    request: RequestHandle,
    token: Option<TokenRef>,
    response: Option<ResponseHandle>,
}

impl LogoutEvent {
    /// `LogoutEvent::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Security\\Http\\Event\\LogoutEvent";

    /// `new LogoutEvent($request, $token)`.
    pub fn new(request: RequestHandle, token: Option<TokenRef>) -> Self {
        Self {
            parent: Event::new(),
            request,
            token,
            response: None,
        }
    }

    /// `getRequest()`.
    pub fn get_request(&self) -> &RequestHandle {
        &self.request
    }

    /// `getToken()`.
    pub fn get_token(&self) -> Option<&TokenRef> {
        self.token.as_ref()
    }

    /// `setResponse($response)`.
    pub fn set_response(&mut self, response: ResponseHandle) {
        self.response = Some(response);
    }

    /// `getResponse()`.
    pub fn get_response(&self) -> Option<&ResponseHandle> {
        self.response.as_ref()
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.parent.stop_propagation();
    }
}

impl EventObject for LogoutEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.parent.is_propagation_stopped()
    }
}
