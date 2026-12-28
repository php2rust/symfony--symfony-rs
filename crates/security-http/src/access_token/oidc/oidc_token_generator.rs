//! Port of Symfony\Component\Security\Http\AccessToken\Oidc\OidcTokenGenerator.php:
//! signed OIDC tokens (compact JWS) for a user identifier.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/Oidc/OidcTokenGenerator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_clock::PsrClockInterface;
use symfony_security_core::Error;

use super::jose::{AlgorithmManager, JwkSet, JwsBuilder, SignatureAlgorithm};
use super::oidc_token_handler::check_audiences;

/// `class OidcTokenGenerator`.
pub struct OidcTokenGenerator {
    algorithm_manager: AlgorithmManager,
    jwkset: JwkSet,
    audiences: Vec<String>,
    issuers: Vec<String>,
    claim: String,
    clock: Option<Arc<dyn PsrClockInterface>>,
}

fn invalid_argument(message: String) -> Error {
    Error::php("InvalidArgumentException", message)
}

impl OidcTokenGenerator {
    /// `new OidcTokenGenerator($algorithmManager, $jwkset, $audience,
    /// $issuers, $claim, $clock)`; PHP's `$claim` default is `'sub'`. The
    /// token names every audience, as a single string when there is one.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` without an audience, or for an empty one.
    pub fn new(
        algorithm_manager: AlgorithmManager,
        jwkset: JwkSet,
        audiences: Vec<String>,
        issuers: Vec<String>,
        claim: &str,
        clock: Option<Arc<dyn PsrClockInterface>>,
    ) -> Result<Self, Error> {
        check_audiences(
            &audiences,
            "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenGenerator::__construct",
            "",
        )?;

        Ok(Self {
            algorithm_manager,
            jwkset,
            audiences,
            issuers,
            claim: claim.to_owned(),
            clock,
        })
    }

    /// `generate($userIdentifier, $algorithmAlias, $issuer, $ttl,
    /// $notBefore)`: `not_before` is a Unix timestamp.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an unknown or missing algorithm or
    /// issuer, no key to sign with, or a negative time to live.
    pub fn generate(
        &self,
        user_identifier: &str,
        algorithm_alias: Option<&str>,
        issuer: Option<&str>,
        ttl: Option<i64>,
        not_before: Option<i64>,
    ) -> Result<String, Error> {
        let algorithm = self.get_algorithm(algorithm_alias)?;
        let Some(jwk) = self.jwkset.select_key("sig", algorithm.as_ref()) else {
            return Err(invalid_argument(format!(
                "No JWK found to sign with \"{}\" algorithm.",
                algorithm.name()
            )));
        };

        let jws_builder = JwsBuilder::new(self.algorithm_manager.clone());
        let now = self
            .clock
            .as_ref()
            .map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
                clock.now().get_timestamp()
            });
        let mut payload = PhpArray::new();
        payload.insert(self.claim.as_str(), Value::from(user_identifier));
        // https://datatracker.ietf.org/doc/html/rfc7519#section-4.1.6
        payload.insert("iat", Value::Int(now));
        // https://datatracker.ietf.org/doc/html/rfc7519#section-4.1.3
        payload.insert(
            "aud",
            match self.audiences.as_slice() {
                [audience] => Value::from(audience.as_str()),
                audiences => Value::Array(PhpArray::list(
                    audiences
                        .iter()
                        .map(|audience| Value::from(audience.as_str())),
                )),
            },
        );
        // https://datatracker.ietf.org/doc/html/rfc7519#section-4.1.1
        payload.insert("iss", Value::from(self.get_issuer(issuer)?));

        if let Some(ttl) = ttl.filter(|ttl| *ttl != 0) {
            if ttl < 0 {
                return Err(invalid_argument(
                    "Time to live must be a positive integer.".to_owned(),
                ));
            }
            // https://datatracker.ietf.org/doc/html/rfc7519#section-4.1.4
            payload.insert("exp", Value::Int(now + ttl));
        }

        if let Some(not_before) = not_before {
            // https://datatracker.ietf.org/doc/html/rfc7519#section-4.1.5
            payload.insert("nbf", Value::Int(not_before));
        }

        let payload =
            php2rs_compatibility_tools::value::json::encode(&Value::Array(payload), 0, 512)
                .ok()
                .and_then(|encoded| encoded.json)
                .ok_or_else(|| {
                    Error::php(
                        "JsonException",
                        "Malformed UTF-8 characters, possibly incorrectly encoded",
                    )
                })?;
        let mut header = PhpArray::new();
        header.insert("alg", Value::from(algorithm.name()));
        // https://datatracker.ietf.org/doc/html/rfc9068#section-2.1
        header.insert("typ", Value::from("at+jwt"));
        Ok(jws_builder
            .with_payload(payload)
            .sign(jwk, header)?
            .serialize())
    }

    /// `getAlgorithm($alias)`.
    fn get_algorithm(&self, alias: Option<&str>) -> Result<Arc<dyn SignatureAlgorithm>, Error> {
        if let Some(alias) = alias.filter(|a| !a.is_empty() && *a != "0") {
            if !self.algorithm_manager.has(alias) {
                return Err(invalid_argument(format!(
                    "\"{alias}\" is not a valid algorithm. Available algorithms: \"{}\".",
                    self.algorithm_manager.list().join("\", \"")
                )));
            }
            return self.algorithm_manager.get(alias);
        }

        let list = self.algorithm_manager.list();
        if list.len() != 1 {
            return Err(invalid_argument(format!(
                "Please choose an algorithm. Available algorithms: \"{}\".",
                list.join("\", \"")
            )));
        }
        self.algorithm_manager.get(list[0])
    }

    /// `getIssuer($issuer)`.
    fn get_issuer(&self, issuer: Option<&str>) -> Result<String, Error> {
        if let Some(issuer) = issuer.filter(|i| !i.is_empty() && *i != "0") {
            if !self.issuers.iter().any(|i| i == issuer) {
                return Err(invalid_argument(format!(
                    "\"{issuer}\" is not a valid issuer. Available issuers: \"{}\".",
                    self.issuers.join("\", \"")
                )));
            }
            return Ok(issuer.to_owned());
        }

        if self.issuers.len() != 1 {
            return Err(invalid_argument(format!(
                "Please choose an issuer. Available issuers: \"{}\".",
                self.issuers.join("\", \"")
            )));
        }
        Ok(self.issuers[0].clone())
    }
}
