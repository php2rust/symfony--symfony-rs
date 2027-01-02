//! Port of Symfony\Component\Security\Http\Event\OidcAuthorizationRequestEvent.php:
//! dispatched before the user is redirected to the OIDC authorization
//! endpoint.
//!
//! The extra parameters of the authorization request can then be computed
//! per request, e.g. a `ui_locales` that follows the current locale or a
//! `login_hint` read from the session.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Event/OidcAuthorizationRequestEvent.php

use symfony_event_dispatcher::{Event, EventObject};
use symfony_http_foundation::request_stack::RequestHandle;

/// `final class OidcAuthorizationRequestEvent extends Event`.
#[derive(Clone)]
pub struct OidcAuthorizationRequestEvent {
    parent: Event,
    request: RequestHandle,
    firewall_name: String,
    params: Vec<(String, String)>,
}

impl OidcAuthorizationRequestEvent {
    /// `OidcAuthorizationRequestEvent::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Http\\Event\\OidcAuthorizationRequestEvent";

    /// `new OidcAuthorizationRequestEvent($request, $firewallName,
    /// $params)`: the extra parameters of the authorization request, the
    /// configured ones at the start.
    pub fn new(
        request: RequestHandle,
        firewall_name: impl Into<String>,
        params: Vec<(String, String)>,
    ) -> Self {
        Self {
            parent: Event::new(),
            request,
            firewall_name: firewall_name.into(),
            params,
        }
    }

    /// `getRequest()`.
    pub fn get_request(&self) -> &RequestHandle {
        &self.request
    }

    /// `getFirewallName()`.
    pub fn get_firewall_name(&self) -> &str {
        &self.firewall_name
    }

    /// `getParams()`.
    pub fn get_params(&self) -> &[(String, String)] {
        &self.params
    }

    /// `setParams($params)`: replaces the whole list of extra parameters.
    ///
    /// Use [`Self::set_param`] and [`Self::remove_param`] to touch one
    /// parameter, so that several listeners can each set their own without
    /// overwriting what the others did.
    pub fn set_params(&mut self, params: Vec<(String, String)>) {
        self.params = params;
    }

    /// `setParam($name, $value)`.
    pub fn set_param(&mut self, name: &str, value: impl Into<String>) {
        let value = value.into();
        match self.params.iter_mut().find(|(known, _)| known == name) {
            Some((_, known)) => *known = value,
            None => self.params.push((name.to_owned(), value)),
        }
    }

    /// `removeParam($name)`.
    pub fn remove_param(&mut self, name: &str) {
        self.params.retain(|(known, _)| known != name);
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.parent.stop_propagation();
    }
}

impl EventObject for OidcAuthorizationRequestEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        self.parent.is_propagation_stopped()
    }
}
