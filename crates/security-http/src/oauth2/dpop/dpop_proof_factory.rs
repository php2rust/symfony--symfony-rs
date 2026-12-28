//! Port of Symfony\Component\Security\Http\OAuth2\Dpop\DpopProofFactory.php:
//! signs the `DPoP` proofs of RFC 9449, which bind what a client is given to the
//! key that it holds.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/Dpop/DpopProofFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use sha2::Digest as _;
use symfony_clock::PsrClockInterface;
use symfony_security_core::Error;

use crate::access_token::oidc::jose::{
    AlgorithmManager, Jwk, JwsBuilder, SignatureAlgorithm, base64url_encode,
};
use crate::oauth2::{json, jws_algorithms};
use crate::oidc::{bin2hex, invalid_argument, now, random_bytes};

/// The `typ` of a proof (RFC 9449, Section 4.2).
const TYPE: &str = "dpop+jwt";

/// `final class DpopProofFactory`.
pub struct DpopProofFactory {
    signing_key: Jwk,
    algorithm: Arc<dyn SignatureAlgorithm>,
    public_key: PhpArray,
    clock: Option<Arc<dyn PsrClockInterface>>,
}

impl std::fmt::Debug for DpopProofFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DpopProofFactory")
            .field("algorithm", &self.algorithm.name())
            .field("public_key", &self.public_key)
            .finish_non_exhaustive()
    }
}

impl DpopProofFactory {
    /// `new DpopProofFactory($signingKey, $algorithm, $clock)`: the private
    /// key of the client, and the JWA name of the algorithm (`ES256` by
    /// default in PHP).
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an algorithm that is not asymmetric,
    /// a key that it cannot sign with, or a public key.
    pub fn new(
        signing_key: Jwk,
        algorithm: &str,
        clock: Option<Arc<dyn PsrClockInterface>>,
    ) -> Result<Self, Error> {
        let Some(signature_algorithm) = jws_algorithms::asymmetric(algorithm) else {
            return Err(invalid_argument(format!(
                "The \"{algorithm}\" algorithm cannot sign a DPoP proof. Use one of \"{}\".",
                jws_algorithms::ASYMMETRIC.join("\", \"")
            )));
        };
        // read here and not at the first signature: the first proof is signed
        // on the callback of a user who has already logged in at the provider
        jws_algorithms::check_key(&signing_key, &*signature_algorithm)?;

        if !signing_key.has("d") {
            return Err(invalid_argument(
                "A DPoP proof must be signed with the private key of the client, and the given JWK has no \"d\" parameter: it is the public key.",
            ));
        }

        // the header of every proof carries the members RFC 7638 names a
        // public key by and nothing else, since any other member may be private
        let mut public_key = PhpArray::new();
        for (name, value) in signing_key.all() {
            if ["kty", "crv", "x", "y", "n", "e"]
                .iter()
                .any(|member| name.bytes().as_ref() == member.as_bytes())
            {
                public_key.insert(name.clone(), value.clone());
            }
        }

        Ok(Self {
            signing_key,
            algorithm: signature_algorithm,
            public_key,
            clock,
        })
    }

    /// `getKeyThumbprint()`: the RFC 7638 thumbprint of the key, which is
    /// what a `cnf.jkt` and a `dpop_jkt` name.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for members that JSON cannot hold.
    pub fn get_key_thumbprint(&self) -> Result<String, Error> {
        self.signing_key.thumbprint()
    }

    /// `createProof($method, $url, $accessToken, $nonce)`: signs a proof for
    /// the request about to be made.
    ///
    /// # Errors
    ///
    /// `\JsonException` for a claim that is not UTF-8, or a key that cannot
    /// sign.
    pub fn create_proof(
        &self,
        method: &str,
        url: &str,
        access_token: Option<&str>,
        nonce: Option<&str>,
    ) -> Result<String, Error> {
        let now = now(self.clock.as_ref());
        let mut claims = PhpArray::new();
        claims.insert("jti", Value::from(bin2hex(&random_bytes(16)?)));
        claims.insert("htm", Value::from(method.to_ascii_uppercase()));
        claims.insert("htu", Value::from(strip_url(url)));
        claims.insert("iat", Value::Int(now));
        if let Some(access_token) = access_token {
            claims.insert(
                "ath",
                Value::from(base64url_encode(&sha2::Sha256::digest(
                    access_token.as_bytes(),
                ))),
            );
        }
        if let Some(nonce) = nonce {
            claims.insert("nonce", Value::from(nonce));
        }

        let mut header = PhpArray::new();
        header.insert("typ", Value::from(TYPE));
        header.insert("alg", Value::from(self.algorithm.name()));
        header.insert("jwk", Value::Array(self.public_key.clone()));

        Ok(
            JwsBuilder::new(AlgorithmManager::new(vec![Arc::clone(&self.algorithm)]))
                .with_payload(json(claims)?)
                .sign(&self.signing_key, header)?
                .serialize(),
        )
    }
}

/// `stripUrl($url)`: the URL without its query and its fragment.
fn strip_url(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}
