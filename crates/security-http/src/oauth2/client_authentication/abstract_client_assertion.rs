//! Port of Symfony\Component\Security\Http\OAuth2\ClientAuthentication\AbstractClientAssertion.php:
//! authenticates the client with a JWT that it signs itself (RFC 7523,
//! Section 2.2).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/ClientAuthentication/AbstractClientAssertion.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_clock::PsrClockInterface;
use symfony_security_core::Error;

use crate::access_token::oidc::jose::{AlgorithmManager, Jwk, JwsBuilder, SignatureAlgorithm};
use crate::oauth2::{json, set_in};
use crate::oidc::{OidcDiscovery, bin2hex, invalid_argument, now, random_bytes};

/// `AbstractClientAssertion::ASSERTION_TYPE`: the assertion format that RFC
/// 7523, Section 2.2 registers.
pub const ASSERTION_TYPE: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";

/// `AbstractClientAssertion::EXPLICIT_TYPE`: the explicit type of a client
/// authentication JWT (draft-ietf-oauth-rfc7523bis).
pub const EXPLICIT_TYPE: &str = "client-authentication+jwt";

/// `abstract class AbstractClientAssertion`: what `PrivateKeyJwt` and
/// `ClientSecretJwt` hold.
pub struct AbstractClientAssertion {
    signing_key: Jwk,
    algorithm: Arc<dyn SignatureAlgorithm>,
    lifetime: i64,
    clock: Option<Arc<dyn PsrClockInterface>>,
    discovery: Option<Arc<OidcDiscovery>>,
}

impl std::fmt::Debug for AbstractClientAssertion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AbstractClientAssertion")
            .field("algorithm", &self.algorithm.name())
            .field("lifetime", &self.lifetime)
            .finish_non_exhaustive()
    }
}

impl AbstractClientAssertion {
    /// `parent::__construct($signingKey, $algorithm, $lifetime, $clock,
    /// $discovery)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for a lifetime that is not positive.
    pub(super) fn new(
        signing_key: Jwk,
        algorithm: Arc<dyn SignatureAlgorithm>,
        lifetime: i64,
        clock: Option<Arc<dyn PsrClockInterface>>,
        discovery: Option<Arc<OidcDiscovery>>,
    ) -> Result<Self, Error> {
        if lifetime <= 0 {
            return Err(invalid_argument(format!(
                "The lifetime of an OAuth2 client assertion must be a positive number of seconds, got {lifetime}."
            )));
        }

        Ok(Self {
            signing_key,
            algorithm,
            lifetime,
            clock,
            discovery,
        })
    }

    /// `authenticate($clientId, $tokenEndpoint, $options)`: adds the
    /// assertion to the token request body.
    ///
    /// # Errors
    ///
    /// What reading the provider's issuer or signing gives.
    pub fn authenticate(
        &self,
        client_id: &str,
        token_endpoint: &str,
        mut options: PhpArray,
    ) -> Result<PhpArray, Error> {
        set_in(
            &mut options,
            "body",
            "client_assertion_type",
            Value::from(ASSERTION_TYPE),
        );
        let assertion = self.create_assertion(client_id, token_endpoint)?;
        set_in(
            &mut options,
            "body",
            "client_assertion",
            Value::from(assertion),
        );

        Ok(options)
    }

    /// `createAssertion($clientId, $tokenEndpoint)`: the assertion of RFC
    /// 7523, Section 3. Its audience is the provider's issuer when the
    /// discovery was given, else the endpoint.
    fn create_assertion(&self, client_id: &str, token_endpoint: &str) -> Result<String, Error> {
        let now = now(self.clock.as_ref());
        let audience = match &self.discovery {
            Some(discovery) => discovery.get_issuer()?,
            None => token_endpoint.to_owned(),
        };

        let mut claims = PhpArray::new();
        claims.insert("iss", Value::from(client_id));
        claims.insert("sub", Value::from(client_id));
        claims.insert("aud", Value::from(audience));
        claims.insert("jti", Value::from(bin2hex(&random_bytes(16)?)));
        claims.insert("iat", Value::Int(now));
        claims.insert("exp", Value::Int(now.saturating_add(self.lifetime)));

        let mut header = PhpArray::new();
        header.insert("alg", Value::from(self.algorithm.name()));
        if self.discovery.is_some() {
            header.insert("typ", Value::from(EXPLICIT_TYPE));
        }
        if let Ok(kid @ Value::String(_)) = self.signing_key.get("kid") {
            header.insert("kid", kid.clone());
        }

        Ok(
            JwsBuilder::new(AlgorithmManager::new(vec![Arc::clone(&self.algorithm)]))
                .with_payload(json(claims)?)
                .sign(&self.signing_key, header)?
                .serialize(),
        )
    }
}

/// The message of `createAlgorithm()` for an algorithm that the method does
/// not allow.
pub(super) fn refused_algorithm(algorithm: &str, allowed: &[&str], method: &str) -> Error {
    invalid_argument(format!(
        "The \"{algorithm}\" algorithm cannot sign a \"{method}\" client assertion. Use one of \"{}\".",
        allowed.join("\", \"")
    ))
}
