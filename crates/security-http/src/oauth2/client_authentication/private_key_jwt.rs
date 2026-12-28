//! Port of Symfony\Component\Security\Http\OAuth2\ClientAuthentication\PrivateKeyJwt.php:
//! authenticates the client with an assertion signed by its private key (OIDC
//! Core 1.0, Section 9).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/ClientAuthentication/PrivateKeyJwt.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_clock::PsrClockInterface;
use symfony_security_core::Error;

use super::abstract_client_assertion::refused_algorithm;
use super::{AbstractClientAssertion, ClientAuthenticationInterface};
use crate::access_token::oidc::jose::Jwk;
use crate::oauth2::jws_algorithms;
use crate::oidc::{OidcDiscovery, invalid_argument};

const METHOD: &str = "private_key_jwt";

/// `final class PrivateKeyJwt extends AbstractClientAssertion`.
#[derive(Debug)]
pub struct PrivateKeyJwt {
    assertion: AbstractClientAssertion,
}

impl PrivateKeyJwt {
    /// `new PrivateKeyJwt($signingKey, $algorithm, $lifetime, $clock, $discovery)`; PHP's
    /// defaults are `RS256` and 60 seconds.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an algorithm that the method does not
    /// allow, a key that it cannot sign with, or a lifetime that is not
    /// positive.
    pub fn new(
        signing_key: Jwk,
        algorithm: &str,
        lifetime: i64,
        clock: Option<Arc<dyn PsrClockInterface>>,
        discovery: Option<Arc<OidcDiscovery>>,
    ) -> Result<Self, Error> {
        let algorithm = jws_algorithms::asymmetric(algorithm)
            .ok_or_else(|| refused_algorithm(algorithm, &jws_algorithms::ASYMMETRIC, METHOD))?;
        jws_algorithms::check_key(&signing_key, &*algorithm)?;

        if !signing_key.has("d") {
            return Err(invalid_argument(
                "The \"private_key_jwt\" client assertion must be signed with the private key of the client, and the given JWK has no \"d\" parameter: it is the public key. Register that public key at the provider, and sign with the private one.",
            ));
        }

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

impl ClientAuthenticationInterface for PrivateKeyJwt {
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
