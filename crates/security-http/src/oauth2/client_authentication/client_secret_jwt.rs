//! Port of Symfony\Component\Security\Http\OAuth2\ClientAuthentication\ClientSecretJwt.php:
//! authenticates the client with an assertion signed with its secret (OIDC Core
//! 1.0, Section 9).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/ClientAuthentication/ClientSecretJwt.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_clock::PsrClockInterface;
use symfony_security_core::Error;

use super::abstract_client_assertion::refused_algorithm;
use super::{AbstractClientAssertion, ClientAuthenticationInterface};
use crate::access_token::oidc::jose::{Jwk, base64url_encode};
use crate::oauth2::jws_algorithms;
use crate::oidc::{OidcDiscovery, invalid_argument};

const METHOD: &str = "client_secret_jwt";

/// `final class ClientSecretJwt extends AbstractClientAssertion`.
#[derive(Debug)]
pub struct ClientSecretJwt {
    assertion: AbstractClientAssertion,
}

impl ClientSecretJwt {
    /// `new ClientSecretJwt($clientSecret, $algorithm, $lifetime, $clock, $discovery)`; PHP's
    /// defaults are `HS256` and 60 seconds.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an algorithm that the method does not
    /// allow, a key that it cannot sign with, or a lifetime that is not
    /// positive.
    pub fn new(
        client_secret: &str,
        algorithm: &str,
        lifetime: i64,
        clock: Option<Arc<dyn PsrClockInterface>>,
        discovery: Option<Arc<OidcDiscovery>>,
    ) -> Result<Self, Error> {
        let mac_algorithm = jws_algorithms::mac(algorithm)
            .ok_or_else(|| refused_algorithm(algorithm, &jws_algorithms::MAC, METHOD))?;
        let mut key = PhpArray::new();
        key.insert("kty", Value::from("oct"));
        key.insert("k", Value::from(base64url_encode(client_secret.as_bytes())));
        let signing_key = Jwk::new(key)?;
        // the algorithm is exercised once on the key, so that a secret that it
        // refuses fails on the service rather than on the first token request
        if let Err(e) = mac_algorithm.sign(&signing_key, b"") {
            return Err(invalid_argument(format!(
                "The OAuth2 client secret cannot key a \"client_secret_jwt\" assertion signed with \"{algorithm}\", which rejected it: \"{}\" Ask the provider for a longer secret, or authenticate the client with \"PrivateKeyJwt\".",
                e.message
            ))
            .with_previous(e));
        }
        let algorithm = mac_algorithm;

        Ok(Self {
            assertion: AbstractClientAssertion::new(
                signing_key,
                algorithm,
                lifetime,
                clock,
                discovery,
            )?,
        })
    }
}

impl ClientAuthenticationInterface for ClientSecretJwt {
    fn authenticate(
        &self,
        client_id: &str,
        token_endpoint: &str,
        options: PhpArray,
    ) -> Result<PhpArray, Error> {
        self.assertion
            .authenticate(client_id, token_endpoint, options)
    }

    fn get_method(&self) -> &str {
        METHOD
    }
}
