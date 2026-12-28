//! Port of Symfony\Component\Security\Http\Oidc\OidcLogoutToken.php:
//! validates the claims of an `OpenID` Connect logout token.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Oidc/OidcLogoutToken.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_clock::PsrClockInterface;
use symfony_security_core::Error;

use super::authentication;
use crate::access_token::oidc::jose::{ClaimChecker, check_claims};

/// `OidcLogoutToken::EVENT`: the member of the `events` claim that makes a
/// JWT a logout token (Back-Channel Logout 1.0, Section 2.4).
pub const EVENT: &str = "http://schemas.openid.net/event/backchannel-logout";

/// `final class OidcLogoutToken`.
pub struct OidcLogoutToken {
    clock: Arc<dyn PsrClockInterface>,
    allowed_time_drift: i64,
}

impl OidcLogoutToken {
    /// `new OidcLogoutToken($clock, $allowedTimeDrift)`; PHP's drift default
    /// is 0.
    pub fn new(clock: Arc<dyn PsrClockInterface>, allowed_time_drift: i64) -> Self {
        Self {
            clock,
            allowed_time_drift,
        }
    }

    /// `validateClaims($claims, $expectedIssuer, $expectedAudience)`: the
    /// `sid` of the provider session that ended, per Back-Channel Logout
    /// 1.0, Section 2.6. The signature is verified before.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` when the claims are not those of a
    /// logout token of this provider for this client.
    pub fn validate_claims(
        &self,
        claims: &PhpArray,
        expected_issuer: &str,
        expected_audience: &str,
    ) -> Result<String, Error> {
        check_claims(
            claims,
            &[
                ClaimChecker::Issuer(&[expected_issuer.to_owned()]),
                ClaimChecker::Audience(expected_audience),
                ClaimChecker::IssuedAt,
                ClaimChecker::ExpirationTime,
            ],
            &["iss", "aud", "iat", "exp", "jti", "events"],
            self.clock.now().get_timestamp(),
            self.allowed_time_drift,
        )
        .map_err(|e| {
            authentication(format!("Invalid logout token: \"{}\"", e.message)).with_previous(e)
        })?;

        // Section 2.4: a logout token carries no "nonce", and Section 2.6 has
        // the client check it, which is what keeps an ID token from being
        // replayed as a logout token
        if claims.get(&Key::from("nonce")).is_some() {
            return Err(authentication(
                "Invalid logout token: it carries a \"nonce\" claim, which only an ID token does.",
            ));
        }

        let event = match claims.get(&Key::from("events")) {
            Some(Value::Array(events)) => events.get(&Key::from(EVENT)),
            _ => None,
        };
        if !matches!(event, Some(Value::Array(_))) {
            return Err(authentication(format!(
                "Invalid logout token: the \"events\" claim must be an object carrying the \"{EVENT}\" member."
            )));
        }

        match claims.get(&Key::from("sid")) {
            Some(Value::String(sid)) if !sid.is_empty() => Ok(sid.to_string_lossy().into_owned()),
            _ => Err(authentication(
                "Invalid logout token: the \"sid\" claim must be a non-empty string naming the session that ended.",
            )),
        }
    }
}
