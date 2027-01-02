//! Port of Symfony\Component\Security\Http\Authenticator\Oidc\OidcTokenRefresher.php:
//! renews the `OpenID` Connect tokens that a security token carries, with
//! the refresh token grant of RFC 6749, Section 6.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Oidc/OidcTokenRefresher.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_clock::PsrClockInterface;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;

use super::oidc_id_token::is_numeric;
use super::{OidcClientInterface, OidcIdToken, OidcSignatureVerifier};
use crate::oidc::oidc_back_channel_logout::issuer_of;
use crate::oidc::{OidcDiscovery, authentication, is_client_error, now};
use crate::util::hash_equals;

/// `final class OidcTokenRefresher`.
pub struct OidcTokenRefresher {
    client: Arc<dyn OidcClientInterface>,
    discovery: Arc<OidcDiscovery>,
    id_token: Arc<OidcIdToken>,
    client_id: String,
    signature_verifier: Option<Arc<OidcSignatureVerifier>>,
    leeway: i64,
    clock: Option<Arc<dyn PsrClockInterface>>,
    firewall_name: Option<String>,
}

/// `$token->hasAttribute($name) ? $token->getAttribute($name) : null`.
pub(crate) fn attribute(token: &TokenRef, name: &str) -> Result<Value, Error> {
    if token.has_attribute(name) {
        token.get_attribute(name)
    } else {
        Ok(Value::Null)
    }
}

/// A non-empty string.
pub(crate) fn string(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(text)) if !text.is_empty() => Some(text.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// `is_numeric($expiresIn) ? $now + (int) $expiresIn : null`.
pub(crate) fn expires_at(
    token_data: &PhpArray,
    clock: Option<&Arc<dyn PsrClockInterface>>,
) -> Value {
    token_data
        .get(&Key::from("expires_in"))
        .filter(|expires_in| is_numeric(expires_in))
        .map_or(Value::Null, |expires_in| {
            Value::Int(
                now(clock)
                    .saturating_add(php2rs_compatibility_tools::value::ops::to_int(expires_in)),
            )
        })
}

impl OidcTokenRefresher {
    /// `new OidcTokenRefresher($client, $discovery, $idToken, $clientId)`,
    /// with 30 seconds of leeway.
    pub fn new(
        client: Arc<dyn OidcClientInterface>,
        discovery: Arc<OidcDiscovery>,
        id_token: Arc<OidcIdToken>,
        client_id: impl Into<String>,
    ) -> Self {
        Self {
            client,
            discovery,
            id_token,
            client_id: client_id.into(),
            signature_verifier: None,
            leeway: 30,
            clock: None,
            firewall_name: None,
        }
    }

    /// `$signatureVerifier`: verifies the signature of a refreshed ID token;
    /// `None` decodes it without verifying it.
    #[must_use]
    pub fn with_signature_verifier(mut self, verifier: Option<Arc<OidcSignatureVerifier>>) -> Self {
        self.signature_verifier = verifier;
        self
    }

    /// `$leeway`: how many seconds before its expiry the access token is
    /// renewed, so that one handed to a downstream call does not expire in
    /// flight.
    #[must_use]
    pub const fn with_leeway(mut self, leeway: i64) -> Self {
        self.leeway = leeway;
        self
    }

    /// `$clock`: `None` for the system time.
    #[must_use]
    pub fn with_clock(mut self, clock: Option<Arc<dyn PsrClockInterface>>) -> Self {
        self.clock = clock;
        self
    }

    /// `$firewallName`: the firewall whose security tokens are renewed;
    /// `None` for those of any firewall.
    #[must_use]
    pub fn with_firewall_name(mut self, firewall_name: Option<&str>) -> Self {
        self.firewall_name = firewall_name.map(str::to_owned);
        self
    }

    /// `refreshIfNeeded($token)`: renews the access token when it is about
    /// to expire, and reports whether it did.
    ///
    /// Nothing happens when the security token carries no refresh token, or
    /// when the token endpoint reported no `expires_in`, as nothing then
    /// says the access token went stale.
    ///
    /// # Errors
    ///
    /// As [`Self::refresh`].
    pub fn refresh_if_needed(&self, token: &TokenRef) -> Result<bool, Error> {
        let refresh_token = attribute(token, "oauth2_refresh_token")?;
        let expires_at = attribute(token, "oauth2_access_token_expires_at")?;
        if string(Some(&refresh_token)).is_none()
            || !is_numeric(&expires_at)
            || !self.is_token_of_the_firewall(token)
        {
            return Ok(false);
        }

        if now(self.clock.as_ref()).saturating_add(self.leeway)
            < php2rs_compatibility_tools::value::ops::to_int(&expires_at)
        {
            return Ok(false);
        }

        self.refresh(token)?;

        Ok(true)
    }

    /// `refresh($token)`: renews the access token, whatever its expiry, and
    /// stores the new tokens.
    ///
    /// The security token receives the access token and its expiry, the
    /// refresh token when the provider rotated it, and the ID token and its
    /// `sid` when it issued a new one.
    ///
    /// # Errors
    ///
    /// `OidcInvalidGrantException` when the provider no longer honors the
    /// refresh token; another `AuthenticationException` when the renewal
    /// fails for any other reason.
    pub fn refresh(&self, token: &TokenRef) -> Result<(), Error> {
        if !self.is_token_of_the_firewall(token) {
            return Err(authentication(format!(
                "The security token was created by the \"{}\" firewall: its refresh token belongs to the provider of that firewall.",
                token
                    .firewall_name()
                    .unwrap_or_else(|| "unknown".to_owned())
            )));
        }

        let Some(refresh_token) = string(Some(&attribute(token, "oauth2_refresh_token")?)) else {
            return Err(authentication(
                "The security token carries no OIDC refresh token: the access token cannot be renewed.",
            ));
        };

        let token_data = self.client.refresh_token(&refresh_token, &[])?;

        let Some(access_token) = string(token_data.get(&Key::from("access_token"))) else {
            return Err(authentication(
                "The token endpoint response does not contain a valid \"access_token\".",
            ));
        };

        // the whole response is validated before anything is stored, so that
        // a rejected ID token leaves the security token exactly as it was
        if let Some(id_token) = token_data
            .get(&Key::from("id_token"))
            .filter(|id_token| !id_token.is_null())
        {
            let claims = match self.verify_refreshed_id_token(token, id_token) {
                Ok(claims) => claims,
                Err(e) => {
                    // the ID token isn't rejected when the provider keys
                    // cannot be fetched: the next attempt needs the new
                    // refresh token
                    if e.is_authentication_exception()
                        && e.previous.as_deref().is_some_and(is_client_error)
                    {
                        store_refresh_token(token, &token_data)?;
                    }

                    return Err(e);
                }
            };
            token.set_attribute("oidc_id_token", id_token.clone())?;
            if let Some(sid) = string(claims.get(&Key::from("sid"))) {
                token.set_attribute("oidc_sid", Value::from(sid.as_str()))?;
            }
        }

        token.set_attribute("oauth2_access_token", Value::from(access_token.as_str()))?;
        token.set_attribute(
            "oauth2_access_token_expires_at",
            expires_at(&token_data, self.clock.as_ref()),
        )?;

        store_refresh_token(token, &token_data)
    }

    /// `verifyRefreshedIdToken($token, $idToken)`: the claims of an ID token
    /// that the refresh token grant returned, validated by the rules of OIDC
    /// Core 1.0, Section 12.2.
    ///
    /// Neither a `nonce` nor a `max_age` is checked here: no authorization
    /// request was made, and the `auth_time` claim still reports the original
    /// authentication.
    fn verify_refreshed_id_token(
        &self,
        token: &TokenRef,
        id_token: &Value,
    ) -> Result<PhpArray, Error> {
        let Some(id_token) = string(Some(id_token)) else {
            return Err(authentication(
                "The token endpoint response does not contain a valid \"id_token\".",
            ));
        };

        let claims = match &self.signature_verifier {
            Some(verifier) => verifier.verify(&id_token)?,
            None => self.id_token.decode(&id_token)?,
        };
        self.id_token.validate_claims(
            &claims,
            &issuer_of(&self.discovery.get_configuration()?),
            &self.client_id,
            None,
            None,
        )?;

        let Some(previous_id_token) = string(Some(&attribute(token, "oidc_id_token")?)) else {
            return Err(authentication(
                "The security token carries no OIDC ID token to compare the refreshed one against.",
            ));
        };

        let previous = self.id_token.decode(&previous_id_token)?;
        let subject = |claims: &PhpArray| match claims.get(&Key::from("sub")) {
            Some(Value::String(sub)) => Some(sub.as_bytes().to_vec()),
            _ => None,
        };
        match (subject(&previous), subject(&claims)) {
            (Some(previous), Some(sub)) if hash_equals(&previous, &sub) => Ok(claims),
            _ => Err(authentication(
                "The \"sub\" claim of the refreshed ID token does not match the one of the ID token issued at authentication.",
            )),
        }
    }

    /// `isTokenOfTheFirewall($token)`: firewalls sharing a context share the
    /// security token, and the refresh token of one firewall must not be sent
    /// to the provider of another one.
    fn is_token_of_the_firewall(&self, token: &TokenRef) -> bool {
        self.firewall_name.is_none() || self.firewall_name == token.firewall_name()
    }
}

/// `storeRefreshToken($token, $tokenData)`. RFC 6749, Section 6: issuing a
/// new refresh token is a MAY, and the one just used stays valid until the
/// provider replaces it.
fn store_refresh_token(token: &TokenRef, token_data: &PhpArray) -> Result<(), Error> {
    if let Some(refresh_token) = string(token_data.get(&Key::from("refresh_token"))) {
        token.set_attribute("oauth2_refresh_token", Value::from(refresh_token.as_str()))?;
    }

    Ok(())
}
