//! Port of Symfony\Component\Security\Http\Authenticator\Oidc\OidcSignatureVerifier.php:
//! verifies the signature of an `OpenID` Connect ID token with the keys
//! that the provider publishes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Oidc/OidcSignatureVerifier.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_clock::PsrClockInterface;
use symfony_http_client::contracts::HttpClientInterface;
use symfony_security_core::Error;

use super::oidc_id_token::claims_of;
use super::oidc_jwks;
use crate::access_token::oidc::jose::{
    AlgorithmManager, JwkSet, Jws, JwsVerifier, SignatureAlgorithm, check_header,
};
use crate::access_token::oidc::oidc_token_handler::{
    DiscoveryCache, ExpiringItem, from_cache_error, to_cache_error,
};
use crate::oauth2::jws_algorithms;
use crate::oidc::{OidcDiscovery, authentication, logic, now, xxh128};
use crate::util::hash_equals;

/// How long a JWKS fetched again for an unknown `kid` is kept before another
/// one is allowed, in seconds.
const ROTATION_COOLDOWN: i64 = 60;

/// The optional arguments of `new OidcSignatureVerifier()`.
#[derive(Clone)]
pub struct OidcSignatureVerifierOptions {
    /// `$algorithms`: the signature algorithms that an ID token may be
    /// signed with.
    pub algorithms: Vec<String>,
    /// `$jwksCacheTtl`: the lifetime of the cached JWKS when the provider
    /// advertises none.
    pub jwks_cache_ttl: i64,
    /// `$enforceKeyUsageVerification`: whether to only accept keys
    /// explicitly designated for signature.
    pub enforce_key_usage_verification: bool,
    /// `$clock`: `None` for the system time.
    pub clock: Option<Arc<dyn PsrClockInterface>>,
}

impl Default for OidcSignatureVerifierOptions {
    fn default() -> Self {
        Self {
            algorithms: vec!["RS256".to_owned()],
            jwks_cache_ttl: 3600,
            enforce_key_usage_verification: true,
            clock: None,
        }
    }
}

/// `final class OidcSignatureVerifier`.
pub struct OidcSignatureVerifier {
    discovery: Arc<OidcDiscovery>,
    jwks_cache: Arc<dyn DiscoveryCache>,
    http_client: Arc<dyn HttpClientInterface>,
    options: OidcSignatureVerifierOptions,
}

/// The keys of a cached JWKS, and when they were fetched.
fn cached(jwks: &Value) -> (PhpArray, i64) {
    let Value::Array(jwks) = jwks else {
        return (PhpArray::new(), 0);
    };
    let keys = match jwks.get(&Key::from("keys")) {
        Some(Value::Array(keys)) => keys.clone(),
        _ => PhpArray::new(),
    };
    let fetched_at = jwks
        .get(&Key::from("fetched_at"))
        .map_or(0, php2rs_compatibility_tools::value::ops::to_int);

    (keys, fetched_at)
}

/// `hasKey($keys, $kid)`.
fn has_key(keys: &PhpArray, kid: &str) -> bool {
    keys.iter().any(|(_, key)| {
        matches!(key, Value::Array(key) if key
            .get(&Key::from("kid"))
            .filter(|known| !known.is_null())
            .and_then(Value::to_php_string)
            .is_some_and(|known| hash_equals(kid.as_bytes(), known.as_bytes())))
    })
}

impl OidcSignatureVerifier {
    /// `new OidcSignatureVerifier($discovery, $jwksCache, $httpClient, ...)`.
    pub fn new(
        discovery: Arc<OidcDiscovery>,
        jwks_cache: Arc<dyn DiscoveryCache>,
        http_client: Arc<dyn HttpClientInterface>,
        options: OidcSignatureVerifierOptions,
    ) -> Self {
        Self {
            discovery,
            jwks_cache,
            http_client,
            options,
        }
    }

    /// `verify($idToken)`: the claims of the ID token, its signature
    /// verified. They are only structurally valid: `OidcIdToken` validates
    /// them.
    ///
    /// # Errors
    ///
    /// `\LogicException` for an algorithm that is not supported; an
    /// `AuthenticationException` when the signature cannot be verified; what
    /// the request of the JWKS throws.
    pub fn verify(&self, id_token: &str) -> Result<PhpArray, Error> {
        let algorithms = self.create_algorithm_manager()?;

        let jws = Jws::unserialize(id_token.as_bytes())
            .map_err(|e| authentication("Invalid ID token format.").with_previous(e))?;

        // The "alg" header is checked first, and required: the verifier errs
        // on an algorithm it does not know, "none" among them, instead of
        // reporting a failed verification. Checking it here also rejects a
        // token announcing an algorithm the provider is not configured for
        // before any request is sent to its JWKS.
        check_header(&jws, &algorithms.list(), None, &["alg"]).map_err(|e| {
            authentication(format!(
                "The ID token is not signed with any of the expected algorithms (\"{}\").",
                algorithms.list().join("\", \"")
            ))
            .with_previous(e)
        })?;

        let kid = match jws.protected_header().get(&Key::from("kid")) {
            None | Some(Value::Null) => None,
            Some(Value::String(kid)) => Some(kid.to_string_lossy().into_owned()),
            Some(_) => {
                return Err(authentication(
                    "The ID token \"kid\" header must be a string.",
                ));
            }
        };

        let keys = self.get_keys(kid.as_deref())?;
        if keys.is_empty() {
            return Err(authentication(
                "The OIDC provider published no signing key usable to verify the ID token signature.",
            ));
        }

        let mut data = PhpArray::new();
        data.insert("keys", Value::Array(keys));
        let jwk_set = JwkSet::create_from_key_data(&data)?;
        let verified = JwsVerifier::new(algorithms)
            .verify(&jws, &jwk_set)
            .map_err(|e| {
                authentication("The ID token signature could not be verified.").with_previous(e)
            })?;
        if !verified {
            return Err(authentication("The ID token signature is invalid."));
        }

        claims_of(jws.get_payload())
    }

    /// `createAlgorithmManager()`.
    fn create_algorithm_manager(&self) -> Result<AlgorithmManager, Error> {
        // no MAC algorithm is accepted, so a public key published by the
        // provider can never be turned into the shared secret of an "HS256"
        // token (key confusion)
        self.options
            .algorithms
            .iter()
            .map(|name| {
                jws_algorithms::asymmetric(name).ok_or_else(|| {
                    logic(format!(
                        "Unsupported OIDC ID token signature algorithm \"{name}\". Supported algorithms are: \"{}\".",
                        jws_algorithms::ASYMMETRIC.join("\", \"")
                    ))
                })
            })
            .collect::<Result<Vec<Arc<dyn SignatureAlgorithm>>, _>>()
            .map(AlgorithmManager::new)
    }

    /// The cached value: the JWKS with the time it was fetched, so that the
    /// refetch for a rotation can be limited without a second cache entry.
    fn compute(&self, jwks_uri: &str, item: &mut dyn ExpiringItem) -> Result<Value, Error> {
        let clock = self.options.clock.as_ref();
        let keys = oidc_jwks::fetch_keys(
            self.http_client.as_ref(),
            jwks_uri,
            item,
            self.options.jwks_cache_ttl,
            self.options.enforce_key_usage_verification,
            clock,
        )?;

        Ok(self.entry(PhpArray::list(keys)))
    }

    fn entry(&self, keys: PhpArray) -> Value {
        let mut value = PhpArray::new();
        value.insert("keys", Value::Array(keys));
        value.insert("fetched_at", Value::Int(now(self.options.clock.as_ref())));
        Value::Array(value)
    }

    /// `getKeys($kid)`: the cached signing keys of the provider, fetched
    /// again when none of them has the `kid` that the ID token announces.
    ///
    /// A provider that rotated its keys signs with one the cached JWKS does
    /// not know yet. The refetch is limited, even when it fails, so that
    /// tokens carrying an unknown `kid` cannot drive one outbound request
    /// each.
    fn get_keys(&self, kid: Option<&str>) -> Result<PhpArray, Error> {
        let configuration = self.discovery.get_configuration()?;
        if !matches!(configuration.get(&Key::from("jwks_uri")), Some(Value::String(uri)) if !uri.is_empty())
        {
            return Err(authentication(
                "The OIDC provider announces no \"jwks_uri\", which is required to verify the ID token signature.",
            ));
        }

        // the JWKS carries the very keys the verification relies on, so a
        // discovery document downgrading its transport to plain HTTP must not
        // be honored
        let jwks_uri = self.discovery.get_secure_endpoint("jwks_uri")?;

        // strict and lax filters yield different key sets, so each gets its
        // own entry; the strictness is kept out of the hash, where a
        // "jwks_uri" ending with the marker would collide with the other
        // strictness of the same endpoint
        let cache_key = format!(
            "oidc_jwks.{}{}",
            if self.options.enforce_key_usage_verification {
                ""
            } else {
                "lax."
            },
            xxh128(jwks_uri.as_bytes())
        );
        let jwks = self
            .jwks_cache
            .get(cache_key.as_bytes(), &mut |item, _| {
                self.compute(&jwks_uri, item).map_err(to_cache_error)
            })
            .map_err(|e| from_cache_error(&e))?;
        let (keys, fetched_at) = cached(&jwks);

        let is_rotated = kid.is_some_and(|kid| !has_key(&keys, kid))
            && fetched_at <= now(self.options.clock.as_ref()) - ROTATION_COOLDOWN;
        if !is_rotated {
            return Ok(keys);
        }

        let jwks = self
            .jwks_cache
            .refresh(cache_key.as_bytes(), &mut |item, _| {
                self.compute(&jwks_uri, item)
                    .or_else(|e| {
                        if !e.is_authentication_exception() {
                            return Err(e);
                        }
                        // a failed refetch keeps the cached keys until they
                        // expire, and is limited like a successful one
                        let Some(expiry) = item.expiry() else {
                            return Err(e);
                        };
                        item.expires_at(expiry);

                        Ok(self.entry(keys.clone()))
                    })
                    .map_err(to_cache_error)
            })
            .map_err(|e| from_cache_error(&e))?;

        Ok(cached(&jwks).0)
    }
}
