//! Port of Symfony\Component\Security\Http\EventListener\OidcBackChannelLogoutListener.php:
//! deauthenticates a token whose `OpenID` Connect provider session a back-channel
//! logout ended.
//!
//! It is registered on the global event dispatcher: a firewall dispatcher gets a
//! copy, so that it runs on every firewall of the application. A token names the
//! firewall it was minted on, and only the listener of that firewall acts on it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http EventListener/OidcBackChannelLogoutListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
use symfony_security_core::Error;

use super::listener_call::{event_as, thrown};
use crate::authenticator::oidc::oidc_token_refresher::attribute;
use crate::event::CheckRefreshedUserEvent;
use crate::exception::oidc_session_ended;
use crate::oidc::OidcEndedSessions;

/// `OidcBackChannelLogoutListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\OidcBackChannelLogoutListener";

/// `final class OidcBackChannelLogoutListener`.
pub struct OidcBackChannelLogoutListener {
    ended_sessions: Arc<OidcEndedSessions>,
    firewall_name: String,
}

impl OidcBackChannelLogoutListener {
    /// `new OidcBackChannelLogoutListener($endedSessions, $firewallName)`:
    /// the firewall whose provider sessions `$endedSessions` records.
    pub fn new(ended_sessions: Arc<OidcEndedSessions>, firewall_name: impl Into<String>) -> Self {
        Self {
            ended_sessions,
            firewall_name: firewall_name.into(),
        }
    }

    /// `__invoke($event)`. A token minted on another firewall and one that
    /// names no provider session are left untouched, and cost no lookup.
    ///
    /// # Errors
    ///
    /// What the cache throws.
    pub fn invoke(&self, event: &mut CheckRefreshedUserEvent) -> Result<(), Error> {
        let token = event.get_token();
        if token.firewall_name().as_ref() != Some(&self.firewall_name) {
            return Ok(());
        }

        let Value::String(sid) = attribute(token, "oidc_sid")? else {
            return Ok(());
        };
        if !sid.is_empty() && self.ended_sessions.has(&sid.to_string_lossy())? {
            event.set_user_changed(true, Some(oidc_session_ended("")));
        }

        Ok(())
    }
}

impl Callable for OidcBackChannelLogoutListener {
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
            "__invoke" => self
                .invoke(event_as(
                    event,
                    CLASS,
                    method,
                    CheckRefreshedUserEvent::CLASS,
                )?)
                .map_err(thrown),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}
