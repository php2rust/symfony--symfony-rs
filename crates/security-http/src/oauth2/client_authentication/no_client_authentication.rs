//! Port of Symfony\Component\Security\Http\OAuth2\ClientAuthentication\NoClientAuthentication.php:
//! sends no client credentials, for a public client (RFC 6749, Section 2.1).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/ClientAuthentication/NoClientAuthentication.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_security_core::Error;

use super::ClientAuthenticationInterface;
use crate::oidc::logic;

/// `final class NoClientAuthentication implements
/// ClientAuthenticationInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoClientAuthentication;

fn is(value: Option<&Value>, expected: &str) -> bool {
    matches!(value, Some(Value::String(value)) if value.as_bytes() == expected.as_bytes())
}

impl ClientAuthenticationInterface for NoClientAuthentication {
    /// Refuses an authorization code redeemed without a PKCE verifier: a code
    /// intercepted on the redirect must not be of use without it.
    fn authenticate(
        &self,
        _client_id: &str,
        _token_endpoint: &str,
        options: PhpArray,
    ) -> Result<PhpArray, Error> {
        let body = match options.get(&Key::from("body")) {
            Some(Value::Array(body)) => Some(body),
            _ => None,
        };
        let get = |name: &str| {
            body.and_then(|body| body.get(&Key::from(name)))
                .filter(|value| !matches!(value, Value::Null))
        };
        let redeems_a_code = is(get("grant_type"), "authorization_code") || get("code").is_some();
        let code_verifier = get("code_verifier");
        if redeems_a_code && (code_verifier.is_none() || is(code_verifier, "")) {
            return Err(logic(
                "A public OAuth2 client must exchange the authorization code with PKCE, as it sends no client secret. Pass the code verifier to \"exchangeCode()\", or authenticate the client with a secret.",
            ));
        }

        Ok(options)
    }

    fn get_method(&self) -> &'static str {
        "none"
    }
}
