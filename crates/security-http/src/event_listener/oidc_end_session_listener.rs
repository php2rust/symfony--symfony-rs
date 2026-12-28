//! Port of Symfony\Component\Security\Http\EventListener\OidcEndSessionListener.php:
//! redirects the logout to the `end_session_endpoint` of the `OpenID` Connect
//! provider (RP-Initiated Logout).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/OidcEndSessionListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use psr_log::{ContextValue, LoggerInterface};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, SubscribedMethod,
    Subscription, Throwable, UndefinedMethod,
};
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_kernel::exception::Throwable as KernelThrowable;
use symfony_security_core::Error;

use super::default_logout_listener;
use super::listener_call::event_as;
use crate::event::LogoutEvent;
use crate::http_utils::HttpUtils;
use crate::oidc::{OidcDiscovery, with_query};

/// `OidcEndSessionListener::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\EventListener\\OidcEndSessionListener";

/// `final class OidcEndSessionListener implements EventSubscriberInterface`.
pub struct OidcEndSessionListener {
    discovery: Arc<OidcDiscovery>,
    http_utils: Arc<HttpUtils>,
    post_logout_redirect_path: Option<String>,
    logger: Option<Arc<dyn LoggerInterface>>,
    firewall_name: Option<String>,
}

impl OidcEndSessionListener {
    /// `new OidcEndSessionListener($discovery, $httpUtils,
    /// $postLogoutRedirectPath, $logger, $firewallName)`.
    pub fn new(
        discovery: Arc<OidcDiscovery>,
        http_utils: Arc<HttpUtils>,
        post_logout_redirect_path: Option<&str>,
        logger: Option<Arc<dyn LoggerInterface>>,
        firewall_name: Option<&str>,
    ) -> Self {
        Self {
            discovery,
            http_utils,
            post_logout_redirect_path: post_logout_redirect_path.map(str::to_owned),
            logger,
            firewall_name: firewall_name.map(str::to_owned),
        }
    }

    /// `onLogout($event)`.
    ///
    /// # Errors
    ///
    /// What the discovery (an `AuthenticationException` aside) or the HTTP
    /// utilities throw.
    pub fn on_logout(&self, event: &mut LogoutEvent) -> Result<(), KernelThrowable> {
        let security = |e: Error| -> KernelThrowable { Arc::new(e) };
        // a listener registered earlier already decided the logout response,
        // and whoever sets it first wins, as for the default logout response
        if event.get_response().is_some() {
            return Ok(());
        }

        let Some(token) = event
            .get_token()
            .filter(|token| token.has_attribute("oidc_id_token"))
        else {
            return Ok(());
        };

        // a token created by another firewall of the context holds the ID
        // token of another provider
        if self.firewall_name.is_some() && self.firewall_name != token.firewall_name() {
            return Ok(());
        }

        let id_token = token.get_attribute("oidc_id_token").map_err(security)?;
        if !matches!(id_token, Value::String(_)) {
            return Ok(());
        }

        let end_session_endpoint = match self.discovery.get_secure_endpoint("end_session_endpoint")
        {
            Ok(endpoint) => endpoint,
            Err(e) if e.is_authentication_exception() => {
                // logging out of the application must not depend on the
                // provider being reachable and correctly configured, so the
                // logout stays a local one
                if let Some(logger) = &self.logger {
                    logger.warning(
                        "The OIDC provider does not announce a usable \"end_session_endpoint\"; falling back to a local logout.",
                        vec![(
                            "exception".to_owned(),
                            ContextValue::Exception(Arc::new(e)),
                        )],
                    );
                }

                return Ok(());
            }
            Err(e) => return Err(security(e)),
        };

        let mut params = PhpArray::new();
        params.insert("id_token_hint", id_token);
        if let Some(path) = &self.post_logout_redirect_path {
            let uri = event
                .get_request()
                .with_mut(|r| self.http_utils.generate_uri(r, path.as_bytes()))?;
            params.insert("post_logout_redirect_uri", Value::String(uri));
        }

        let response = RedirectResponse::new(
            with_query(&end_session_endpoint, &params),
            302,
            Vec::<(&str, &str)>::new(),
        )
        .map_err(|e| Arc::new(e) as KernelThrowable)?;
        event.set_response(Handle::new(response.into()));

        Ok(())
    }

    /// `getSubscribedEvents()`: replaces the response of the default logout
    /// listener.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            LogoutEvent::CLASS,
            Subscription::Keyed(SubscribedMethod {
                method: "onLogout",
                priority: Some(65),
                before: vec![default_logout_listener::CLASS],
                after: Vec::new(),
            }),
        )]
    }
}

impl Callable for OidcEndSessionListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "onLogout" => self
                .on_logout(event_as(event, CLASS, method, LogoutEvent::CLASS)?)
                .map_err(|e| Box::new(e) as Throwable),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for OidcEndSessionListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
