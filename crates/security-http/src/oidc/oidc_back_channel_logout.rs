//! Port of Symfony\Component\Security\Http\Oidc\OidcBackChannelLogout.php:
//! records the end of a provider session from the logout token that the
//! provider sends (`OpenID` Connect Back-Channel Logout 1.0).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Oidc/OidcBackChannelLogout.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use psr_log::{ContextValue, LoggerInterface};
use symfony_security_core::Error;

use super::{OidcDiscovery, OidcEndedSessions, OidcLogoutToken, authentication};
use crate::authenticator::oidc::OidcSignatureVerifier;

/// `final class OidcBackChannelLogout`.
pub struct OidcBackChannelLogout {
    signature_verifier: Arc<OidcSignatureVerifier>,
    logout_token: OidcLogoutToken,
    discovery: Arc<OidcDiscovery>,
    client_id: String,
    ended_sessions: Arc<OidcEndedSessions>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl OidcBackChannelLogout {
    /// `new OidcBackChannelLogout($signatureVerifier, $logoutToken,
    /// $discovery, $clientId, $endedSessions, $logger)`.
    pub fn new(
        signature_verifier: Arc<OidcSignatureVerifier>,
        logout_token: OidcLogoutToken,
        discovery: Arc<OidcDiscovery>,
        client_id: impl Into<String>,
        ended_sessions: Arc<OidcEndedSessions>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            signature_verifier,
            logout_token,
            discovery,
            client_id: client_id.into(),
            ended_sessions,
            logger,
        }
    }

    fn warn(&self, message: &str, exception: &Error) {
        if let Some(logger) = &self.logger {
            logger.warning(
                message,
                vec![(
                    "exception".to_owned(),
                    ContextValue::Exception(Arc::new(exception.clone())),
                )],
            );
        }
    }

    /// `logout($logoutToken)`: verifies the logout token, and records the
    /// session it names as ended.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` when the token is not a valid logout
    /// token of the provider, or what the discovery or the cache throws.
    pub fn logout(&self, logout_token: &str) -> Result<(), Error> {
        // nothing of the token is the provider's until its signature says so
        let claims = self.signature_verifier.verify(logout_token).map_err(|e| {
            if !e.is_authentication_exception() {
                return e;
            }
            self.warn("The back-channel logout token could not be verified.", &e);

            // the reason is logged rather than answered: the endpoint is
            // reachable by anyone, and the verifier names what it verifies
            // after the ID token it is built for, which a logout token is not
            authentication("The logout token could not be verified.").with_previous(e)
        })?;

        let sid = self
            .discovery
            .get_configuration()
            .and_then(|configuration| {
                self.logout_token.validate_claims(
                    &claims,
                    &issuer_of(&configuration),
                    &self.client_id,
                )
            })
            .inspect_err(|e| {
                if e.is_authentication_exception() {
                    self.warn("The back-channel logout token was refused.", e);
                }
            })?;

        self.ended_sessions.record(&sid)
    }
}

/// `$configuration['issuer'] ?? ''`.
pub(crate) fn issuer_of(configuration: &php2rs_compatibility_tools::value::PhpArray) -> String {
    match configuration.get(&Key::from("issuer")) {
        Some(Value::String(issuer)) => issuer.to_string_lossy().into_owned(),
        _ => String::new(),
    }
}
