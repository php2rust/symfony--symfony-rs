//! Port of Symfony\Component\Security\Http\Authenticator\Oidc\OidcIdToken.php:
//! decodes and validates `OpenID` Connect ID tokens. The signature is
//! verified by `OidcSignatureVerifier`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Oidc/OidcIdToken.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_clock::PsrClockInterface;
use symfony_security_core::Error;

use crate::access_token::oidc::jose::{ClaimChecker, Jws, check_claims};
use crate::oidc::authentication;
use crate::util::hash_equals;

/// `final class OidcIdToken`.
pub struct OidcIdToken {
    clock: Arc<dyn PsrClockInterface>,
    allowed_time_drift: i64,
}

/// `(string) $value`.
fn text(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_else(|| b"Array".to_vec(), |text| text.as_bytes().to_vec())
}

/// `is_numeric($value)`.
pub(crate) fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(text) => {
            php2rs_compatibility_tools::value::numeric::is_numeric(text.as_bytes())
        }
        _ => false,
    }
}

/// The claims that a JWT payload holds.
pub(crate) fn claims_of(
    payload: Option<&php2rs_compatibility_tools::value::PhpString>,
) -> Result<PhpArray, Error> {
    let payload = payload.map_or(b"".as_slice(), |payload| payload.as_bytes());
    match php2rs_compatibility_tools::value::json::decode_assoc(payload, 512, false) {
        Ok(Value::Array(claims)) => Ok(claims),
        _ => Err(authentication("Invalid ID token payload.")),
    }
}

impl OidcIdToken {
    /// `new OidcIdToken($clock, $allowedTimeDrift)`; PHP's drift default is
    /// 0.
    pub fn new(clock: Arc<dyn PsrClockInterface>, allowed_time_drift: i64) -> Self {
        Self {
            clock,
            allowed_time_drift,
        }
    }

    /// `decode($jwt)`: the claims of a JWT, its signature not verified.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` when the token cannot be decoded.
    #[expect(
        clippy::unused_self,
        reason = "an instance method in PHP, which a caller may replace with this object"
    )]
    pub fn decode(&self, jwt: &str) -> Result<PhpArray, Error> {
        let jws = Jws::unserialize(jwt.as_bytes())
            .map_err(|_| authentication("Invalid ID token format."))?;

        claims_of(jws.get_payload())
    }

    /// `validateClaims($claims, $expectedIssuer, $expectedAudience,
    /// $expectedNonce, $maxAge)`, per OIDC Core 1.0, Section 3.1.3.7.
    ///
    /// # Errors
    ///
    /// An `AuthenticationException` for a claim that is not valid.
    pub fn validate_claims(
        &self,
        claims: &PhpArray,
        expected_issuer: &str,
        expected_audience: &str,
        expected_nonce: Option<&str>,
        max_age: Option<i64>,
    ) -> Result<(), Error> {
        let now = self.clock.now().get_timestamp();
        check_claims(
            claims,
            &[
                ClaimChecker::Issuer(&[expected_issuer.to_owned()]),
                ClaimChecker::Audience(expected_audience),
                ClaimChecker::IssuedAt,
                ClaimChecker::NotBefore,
                ClaimChecker::ExpirationTime,
            ],
            &["iss", "aud", "exp", "iat", "sub"],
            now,
            self.allowed_time_drift,
        )
        .map_err(|e| {
            authentication(format!("Invalid ID token: \"{}\"", e.message)).with_previous(e)
        })?;

        let claim = |name: &str| {
            claims
                .get(&Key::from(name))
                .filter(|value| !value.is_null())
        };

        // "sub" is REQUIRED by OIDC Core 1.0, Section 2 and is the identity
        // the whole login is about; the claim checkers above only prove it is
        // there, and it is checked here rather than by the caller so that a
        // token missing it is rejected before its access token is put to any
        // use, the UserInfo request included
        if !matches!(claim("sub"), Some(Value::String(sub)) if !sub.is_empty()) {
            return Err(authentication(
                "Invalid ID token: the \"sub\" claim must be a non-empty string.",
            ));
        }

        // "azp" is only checked when present: OIDC Core 1.0, Section 3.1.3.7
        // items 3 to 5 are SHOULD, and the audience checker above already
        // ensures the client_id is one of the audiences.
        if claim("azp").is_some_and(|azp| !hash_equals(expected_audience.as_bytes(), &text(azp))) {
            return Err(authentication(
                "ID token \"azp\" claim does not match the expected client_id.",
            ));
        }

        if let Some(expected) = expected_nonce
            && !claim("nonce").is_some_and(|nonce| hash_equals(expected.as_bytes(), &text(nonce)))
        {
            return Err(authentication("ID token nonce does not match."));
        }

        let Some(max_age) = max_age else {
            return Ok(());
        };

        let Some(auth_time) = claim("auth_time").filter(|time| is_numeric(time)) else {
            return Err(authentication(
                "ID token is missing the \"auth_time\" claim required when \"max_age\" is requested.",
            ));
        };
        if now.saturating_sub(php2rs_compatibility_tools::value::ops::to_int(auth_time))
            > max_age.saturating_add(self.allowed_time_drift)
        {
            return Err(authentication(
                "ID token \"auth_time\" exceeds the requested \"max_age\"; re-authentication is required.",
            ));
        }

        Ok(())
    }
}
