//! Port of Symfony\Component\Security\Http\AccessToken\Oidc\OidcTokenHandler.php:
//! the user of a signed OIDC token (a compact JWS), its keys given or
//! discovered.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/Oidc/OidcTokenHandler.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use psr_cache::{CacheItemInterface, Ttl};
use psr_log::{ContextValue, LoggerInterface};
use symfony_cache_contracts::CacheInterface;
use symfony_clock::PsrClockInterface;
use symfony_http_client::contracts::HttpClientInterface;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;

use super::exception::{invalid_signature, missing_claim};
use super::jose::{
    AlgorithmManager, JwkSet, Jws, JwsVerifier, check_algorithm_header, check_claims,
};
use super::jwe::{Jwe, JweDecrypter, check_jwe_header};
use super::oidc_trait::{check_discovered_endpoint, create_user};
use crate::access_token::AccessTokenHandlerInterface;
use crate::access_token::cas::cas2_handler::client_error;
use crate::authenticator::fallback_user_loader::FallbackUserLoader;
use crate::authenticator::passport::badge::UserBadge;

/// The cache item `computeDiscoveryKeys()` sets the lifetime of
/// (`ItemInterface::expiresAfter()`).
pub trait ExpiringItem {
    /// `expiresAfter($seconds)`.
    fn expires_after(&mut self, seconds: i64);
}

impl<I: CacheItemInterface> ExpiringItem for I {
    fn expires_after(&mut self, seconds: i64) {
        CacheItemInterface::expires_after(self, Some(Ttl::Seconds(seconds)));
    }
}

/// What a discovery callback gives the cache: the value, or an error.
pub type DiscoveryResult = Result<Value, psr_cache::Throwable>;

/// The `CacheInterface` of the discovery, whatever its item type.
pub trait DiscoveryCache: Send + Sync {
    /// `get($key, $callback)`.
    ///
    /// # Errors
    ///
    /// What the pool or the callback throws.
    fn get(
        &self,
        key: &[u8],
        callback: &mut dyn FnMut(&mut dyn ExpiringItem, &mut bool) -> DiscoveryResult,
    ) -> DiscoveryResult;

    /// `delete($key)`.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    fn delete(&self, key: &[u8]) -> Result<bool, psr_cache::Throwable>;
}

impl<C> DiscoveryCache for C
where
    C: CacheInterface,
    C::Item: 'static,
{
    fn get(
        &self,
        key: &[u8],
        callback: &mut dyn FnMut(&mut dyn ExpiringItem, &mut bool) -> DiscoveryResult,
    ) -> DiscoveryResult {
        let mut metadata = PhpArray::new();
        CacheInterface::get(
            self,
            key,
            &mut |item: &mut C::Item, save: &mut bool| callback(item, save),
            None,
            &mut metadata,
        )
    }

    fn delete(&self, key: &[u8]) -> Result<bool, psr_cache::Throwable> {
        CacheInterface::delete(self, key)
    }
}

/// An error, as the cache passes it on.
pub(crate) fn to_cache_error(error: Error) -> psr_cache::Throwable {
    Arc::new(error)
}

/// A cache error, back as the error the callback threw.
pub(crate) fn from_cache_error(error: &psr_cache::Throwable) -> Error {
    error
        .downcast_ref::<Error>()
        .cloned()
        .unwrap_or_else(|| Error::php("Exception", error.to_string()))
}

fn bad_credentials(message: &str) -> Error {
    Error::new(Class::BadCredentials, message)
}

/// `new BadCredentialsException('Invalid credentials.', $e->getCode(), $e)`.
pub(crate) fn invalid_credentials(previous: Error) -> Error {
    bad_credentials("Invalid credentials.")
        .with_code(previous.code)
        .with_previous(previous)
}

/// The class of an error (`$e::class`).
pub(crate) fn class_of(error: &Error) -> String {
    error.class.name()
}

/// `final class OidcTokenHandler`.
pub struct OidcTokenHandler {
    signature_algorithm: AlgorithmManager,
    signature_keyset: Option<JwkSet>,
    audience: String,
    issuers: Vec<String>,
    claim: String,
    logger: Option<Arc<dyn LoggerInterface>>,
    clock: Option<Arc<dyn PsrClockInterface>>,
    enforce_key_usage_verification: bool,
    discovery_cache: Option<Arc<dyn DiscoveryCache>>,
    oidc_configuration_cache_key: Option<String>,
    discovery_clients: Vec<Arc<dyn HttpClientInterface>>,
    decryption: Option<Decryption>,
}

/// What `enableJweSupport()` sets.
struct Decryption {
    keyset: JwkSet,
    algorithms: AlgorithmManager,
    enforce: bool,
}

impl OidcTokenHandler {
    /// `new OidcTokenHandler($signatureAlgorithm, $signatureKeyset,
    /// $audience, $issuers, $claim, $logger, $clock)`; PHP's `$claim`
    /// default is `'sub'`.
    pub fn new(
        signature_algorithm: AlgorithmManager,
        signature_keyset: Option<JwkSet>,
        audience: &str,
        issuers: Vec<String>,
        claim: &str,
        logger: Option<Arc<dyn LoggerInterface>>,
        clock: Option<Arc<dyn PsrClockInterface>>,
    ) -> Self {
        Self {
            signature_algorithm,
            signature_keyset,
            audience: audience.to_owned(),
            issuers,
            claim: claim.to_owned(),
            logger,
            clock,
            enforce_key_usage_verification: true,
            discovery_cache: None,
            oidc_configuration_cache_key: None,
            discovery_clients: Vec::new(),
            decryption: None,
        }
    }

    /// `enableJweSupport($decryptionKeyset, $decryptionAlgorithms,
    /// $enforceEncryption)`.
    pub fn enable_jwe_support(
        &mut self,
        decryption_keyset: JwkSet,
        decryption_algorithms: AlgorithmManager,
        enforce_encryption: bool,
    ) {
        self.decryption = Some(Decryption {
            keyset: decryption_keyset,
            algorithms: decryption_algorithms,
            enforce: enforce_encryption,
        });
    }

    /// `enableDiscovery($cache, $client, $oidcConfigurationCacheKey,
    /// $enforceKeyUsageVerification)`: with several clients, the keys are
    /// cached by issuer below the key's `.issuer_keysets` suffix.
    pub fn enable_discovery(
        &mut self,
        cache: Arc<dyn DiscoveryCache>,
        clients: Vec<Arc<dyn HttpClientInterface>>,
        oidc_configuration_cache_key: &str,
        enforce_key_usage_verification: bool,
    ) {
        self.discovery_cache = Some(cache);
        self.oidc_configuration_cache_key = Some(if clients.len() > 1 {
            format!("{oidc_configuration_cache_key}.issuer_keysets")
        } else {
            oidc_configuration_cache_key.to_owned()
        });
        self.discovery_clients = clients;
        self.enforce_key_usage_verification = enforce_key_usage_verification;
    }

    /// `$enforceKeyUsageVerification`, which upstream's tests read by
    /// reflection.
    pub const fn enforce_key_usage_verification(&self) -> bool {
        self.enforce_key_usage_verification
    }

    /// The key set for a token: the given one, or the discovered keys (by
    /// issuer with several providers).
    fn key_set(&self) -> Result<KeySet, Error> {
        if self.discovery_clients.is_empty() {
            return self
                .signature_keyset
                .clone()
                .map(KeySet::Single)
                .ok_or_else(|| {
                    Error::php(
                        "LogicException",
                        "You cannot use the \"oidc\" token handler without JWKSet nor \"discovery\". Please configure JWKSet in the constructor, or call \"enableDiscovery\" method.",
                    )
                });
        }
        let (Some(cache), Some(key)) = (&self.discovery_cache, &self.oidc_configuration_cache_key)
        else {
            unreachable!("enable_discovery() sets the cache with the clients");
        };
        let keys = cache
            .get(key.as_bytes(), &mut |item, _save| {
                self.compute_discovery_keys(item).map_err(to_cache_error)
            })
            .map_err(|e| from_cache_error(&e))?;
        if self.discovery_clients.len() > 1 {
            return Ok(KeySet::ByIssuer(match keys {
                Value::Array(keys) => keys,
                _ => PhpArray::new(),
            }));
        }
        let mut data = PhpArray::new();
        data.insert("keys", keys);
        JwkSet::create_from_key_data(&data).map(KeySet::Single)
    }

    /// `computeDiscoveryKeys($item)`: the signature keys of the providers'
    /// JWKS (by announced issuer with several providers), the item's
    /// lifetime the lowest the providers advertise (one hour without one,
    /// 30 days at most).
    ///
    /// # Errors
    ///
    /// `\LogicException` without a client; `BadCredentialsException`
    /// (`Invalid credentials.`) for any error of the discovery.
    pub fn compute_discovery_keys(&self, item: &mut dyn ExpiringItem) -> Result<Value, Error> {
        let clients = &self.discovery_clients;
        if clients.is_empty() {
            return Err(Error::php(
                "LogicException",
                "No OIDC discovery client configured.",
            ));
        }
        self.discover(clients, item).map_err(|e| {
            if let Some(logger) = &self.logger {
                logger.error(
                    "An error occurred while requesting OIDC certs.",
                    vec![
                        ("error".to_owned(), ContextValue::from(e.message.as_str())),
                        ("trace".to_owned(), ContextValue::from("")),
                    ],
                );
            }
            invalid_credentials(e)
        })
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one block per step of upstream's discovery callback, in its order"
    )]
    fn discover(
        &self,
        clients: &[Arc<dyn HttpClientInterface>],
        item: &mut dyn ExpiringItem,
    ) -> Result<Value, Error> {
        let mut discovered_keys = PhpArray::new();
        let mut min_ttl: Option<i64> = None;
        let bind_keys_to_issuers = clients.len() > 1;
        let mut options = PhpArray::new();
        options.insert("max_redirects", Value::Int(0));

        let mut config_responses = Vec::new();
        for client in clients {
            let response = client
                .request("GET", b".well-known/openid-configuration", options.clone())
                .map_err(|e| client_error(&e))?;
            config_responses.push((client, response));
        }

        let mut jwk_set_responses: Vec<(String, _)> = Vec::new();
        for (client, response) in config_responses {
            let config = response.to_array(true).map_err(|e| client_error(&e))?;
            let mut issuer = String::new();

            if bind_keys_to_issuers {
                let announced = config.get(&Key::from("issuer"));
                let Some(Value::String(announced)) =
                    announced.filter(|i| matches!(i, Value::String(i) if self.issuers.iter().any(|a| a.as_bytes() == i.as_bytes())))
                else {
                    let given = match announced {
                        Some(Value::String(s)) => s.to_string_lossy().into_owned(),
                        Some(other) => other.debug_type(),
                        None => "null".to_owned(),
                    };
                    return Err(Error::php(
                        "RuntimeException",
                        format!("The OIDC provider announced the issuer \"{given}\", which is not allowed."),
                    ));
                };
                issuer = announced.to_string_lossy().into_owned();

                // a provider claiming the issuer of another one would get
                // its keys trusted for that issuer
                if jwk_set_responses.iter().any(|(i, _)| *i == issuer) {
                    return Err(Error::php(
                        "RuntimeException",
                        format!(
                            "The OIDC issuer \"{issuer}\" is announced by more than one discovery document."
                        ),
                    ));
                }
            }

            let url = match response.get_info(Some("url")) {
                Value::String(url) => Some(url.to_string_lossy().into_owned()),
                _ => None,
            };
            let jwks_uri = check_discovered_endpoint(
                config.get(&Key::from("jwks_uri")),
                "jwks_uri",
                url.as_deref(),
            )?;

            let response = client
                .request("GET", jwks_uri.as_bytes(), options.clone())
                .map_err(|e| client_error(&e))?;
            jwk_set_responses.push((issuer, response));
        }

        for (issuer, response) in jwk_set_responses {
            let headers = response.get_headers(true).map_err(|e| client_error(&e))?;
            let first = |name: &str| -> Option<Vec<u8>> {
                match headers.get(&Key::from(name)) {
                    Some(Value::Array(values)) => match values.get(&Key::Int(0)) {
                        Some(Value::String(v)) => Some(v.as_bytes().to_vec()),
                        _ => None,
                    },
                    _ => None,
                }
            };
            let current_ttl =
                if let Some(max_age) = first("cache-control").and_then(|v| max_age(&v)) {
                    Some(max_age)
                } else {
                    let expires = first("expires").unwrap_or_else(|| b"@0".to_vec());
                    let now = php_value::clock::time();
                    let at = php_value::dateparse::strtotime(&expires, now)
                        .ok()
                        .flatten()
                        .unwrap_or(0);
                    Some(at - now).filter(|ttl| *ttl > 0)
                };

            // Default to 1 hour when the provider advertises no TTL
            let current_ttl = current_ttl.filter(|ttl| *ttl != 0).unwrap_or(3600);

            // Apply the lowest TTL found to ensure all keys in the set are
            // still valid
            if min_ttl.is_none_or(|min| current_ttl < min) {
                min_ttl = Some(current_ttl);
            }

            let keys = response.to_array(true).map_err(|e| client_error(&e))?;
            let keys = match keys.get(&Key::from("keys")) {
                Some(Value::Array(keys)) => keys.clone(),
                Some(other) => {
                    return Err(Error::php(
                        "TypeError",
                        format!(
                            "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenHandler::filterSignatureKeys(): Argument #1 ($keys) must be of type array, {} given",
                            other.debug_type()
                        ),
                    ));
                }
                None => {
                    return Err(Error::php(
                        "TypeError",
                        "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenHandler::filterSignatureKeys(): Argument #1 ($keys) must be of type array, null given",
                    ));
                }
            };
            let entry = discovered_keys
                .get(&Key::from(issuer.as_str()))
                .cloned()
                .unwrap_or_else(|| Value::Array(PhpArray::new()));
            let Value::Array(mut list) = entry else {
                unreachable!("an issuer's keys are a list");
            };
            for key in self.filter_signature_keys(&keys) {
                list.push(key).map_err(|_| {
                    Error::php(
                        "Error",
                        "Cannot add element to the array as the next element is already occupied",
                    )
                })?;
            }
            if !list.is_empty() {
                discovered_keys.insert(issuer.as_str(), Value::Array(list));
            }
        }

        // Cap the TTL to 30 days to avoid keeping JWKS indefinitely
        item.expires_after(min_ttl.unwrap_or(3600).min(30 * 24 * 60 * 60));

        Ok(if bind_keys_to_issuers {
            Value::Array(discovered_keys)
        } else {
            discovered_keys
                .get(&Key::from(""))
                .cloned()
                .unwrap_or_else(|| Value::Array(PhpArray::new()))
        })
    }

    /// `filterSignatureKeys($keys)`.
    fn filter_signature_keys(&self, keys: &PhpArray) -> Vec<Value> {
        let has_op = |jwk: &PhpArray, ops: &[&str]| -> Option<bool> {
            match jwk.get(&Key::from("key_ops")) {
                Some(Value::Array(key_ops)) => Some(key_ops.iter().any(|(_, op)| {
                    php_value::ops::to_string(op)
                        .is_ok_and(|op| ops.iter().any(|o| o.as_bytes() == op.as_bytes()))
                })),
                _ => None,
            }
        };
        keys.iter()
            .filter_map(|(_, jwk)| match jwk {
                Value::Array(jwk) => Some((jwk, Value::Array(jwk.clone()))),
                _ => None,
            })
            .filter(|(jwk, _)| {
                let use_ = jwk.get(&Key::from("use"));
                if self.enforce_key_usage_verification {
                    if matches!(use_, Some(Value::String(u)) if u.as_bytes() == b"sig") {
                        return true;
                    }
                    return has_op(jwk, &["sign", "verify"]).unwrap_or(false);
                }

                if matches!(use_, Some(Value::String(u)) if u.as_bytes() == b"enc") {
                    return false;
                }
                if let Some(has_enc) = has_op(
                    jwk,
                    &[
                        "encrypt",
                        "decrypt",
                        "wrapKey",
                        "unwrapKey",
                        "deriveKey",
                        "deriveBits",
                    ],
                ) {
                    let has_sig = has_op(jwk, &["sign", "verify"]).unwrap_or(false);
                    if has_enc && !has_sig {
                        return false;
                    }
                }
                true
            })
            .map(|(_, value)| value)
            .collect()
    }

    /// `loadAndVerifyJws($accessToken, $jwkset)`: the token's claims.
    fn load_and_verify_jws(&self, access_token: &str, key_set: KeySet) -> Result<Value, Error> {
        // Decode the token
        let jws_verifier = JwsVerifier::new(self.signature_algorithm.clone());
        let jws = Jws::unserialize(access_token.as_bytes())?;

        let claims = jws
            .get_payload()
            .and_then(|payload| php_value::json::decode_assoc(payload.as_bytes(), 512, false).ok())
            .unwrap_or(Value::Null);
        let jwkset = match key_set {
            KeySet::Single(jwkset) => jwkset,
            KeySet::ByIssuer(by_issuer) => {
                let issuer = match &claims {
                    Value::Array(claims) => claims.get(&Key::from("iss")),
                    _ => None,
                };
                let Some(Value::String(issuer)) = issuer else {
                    return Err(invalid_signature());
                };
                let Some(Value::Array(keys)) = by_issuer.get(&Key::from(issuer.clone())) else {
                    return Err(invalid_signature());
                };
                let mut data = PhpArray::new();
                data.insert("keys", Value::Array(keys.clone()));
                JwkSet::create_from_key_data(&data)?
            }
        };

        // Verify the signature
        if !jws_verifier.verify(&jws, &jwkset)? {
            return Err(invalid_signature());
        }

        // if this check fails, an InvalidHeaderException is thrown
        check_algorithm_header(&jws, &self.signature_algorithm.list())?;

        Ok(claims)
    }

    /// `decryptIfNeeded($accessToken)`: the payload of an encrypted token,
    /// or the token itself.
    fn decrypt_if_needed(&self, access_token: &str) -> Result<String, Error> {
        let Some(decryption) = &self.decryption else {
            if let Some(logger) = &self.logger {
                logger.debug(
                    "The encrypted tokens (JWE) are not supported. Skipping.",
                    Vec::new(),
                );
            }
            return Ok(access_token.to_owned());
        };
        let decrypted = (|| -> Result<String, Error> {
            let jwe = Jwe::unserialize(access_token.as_bytes())?;
            check_jwe_header(&jwe, &decryption.algorithms.list(), self.now())?;
            let decrypter = JweDecrypter::new(&decryption.algorithms);
            let Some(jwe) = decrypter.decrypt(&jwe, &decryption.keyset)? else {
                return Err(Error::php(
                    "RuntimeException",
                    "The JWE could not be decrypted.",
                ));
            };
            let Some(payload) = jwe.get_payload() else {
                return Err(Error::php("RuntimeException", "The JWE payload is empty."));
            };
            Ok(payload.to_string_lossy().into_owned())
        })();
        match decrypted {
            Err(e) if e.is_a("InvalidArgumentException") || e.is_a("RuntimeException") => {
                if decryption.enforce {
                    if let Some(logger) = &self.logger {
                        logger.error(
                            "An error occurred while decrypting the token.",
                            vec![
                                ("error".to_owned(), ContextValue::from(e.message.as_str())),
                                ("trace".to_owned(), ContextValue::from("")),
                            ],
                        );
                    }
                    return Err(bad_credentials("Encrypted token is required.").with_previous(e));
                }
                if let Some(logger) = &self.logger {
                    logger.debug(
                        "The token decryption failed. Skipping as not mandatory.",
                        Vec::new(),
                    );
                }
                Ok(access_token.to_owned())
            }
            other => other,
        }
    }

    /// `getClock()->now()->getTimestamp()`: the system time (`time()`)
    /// without a clock.
    fn now(&self) -> i64 {
        self.clock
            .as_ref()
            .map_or_else(php_value::clock::time, |clock| clock.now().get_timestamp())
    }

    /// The `try` block of `getUserBadgeFrom()`.
    fn badge(&self, access_token: &str, key_set: KeySet) -> Result<UserBadge, Error> {
        let access_token = self.decrypt_if_needed(access_token)?;
        let claims = self.load_and_verify_jws(&access_token, key_set)?;
        // `verifyClaims(array $claims)`.
        let Value::Array(claims) = claims else {
            return Err(Error::php(
                "TypeError",
                format!(
                    "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenHandler::verifyClaims(): Argument #1 ($claims) must be of type array, {} given",
                    claims.debug_type()
                ),
            ));
        };
        check_claims(&claims, self.now(), &self.audience, &self.issuers)?;

        let identifier = claims
            .get(&Key::from(self.claim.as_str()))
            .filter(|value| value.is_truthy())
            .cloned()
            .ok_or_else(|| missing_claim(&format!("\"{}\" claim not found.", self.claim)))?;
        let identifier = php_value::ops::to_string(&identifier).map_err(Error::thrown)?;

        // UserLoader argument can be overridden by a UserProvider on
        // AccessTokenAuthenticator::authenticate
        let loader_claims = claims.clone();
        let claim = self.claim.clone();
        let loader = FallbackUserLoader::new(move |_: &str, _: Option<&PhpArray>| {
            let mut claims = loader_claims.clone();
            let identifier = claims
                .get(&Key::from(claim.as_str()))
                .cloned()
                .unwrap_or(Value::Null);
            claims.insert("user_identifier", identifier);
            create_user(&claims).map(|user| Some(user.into_ref()))
        });
        UserBadge::with_fallback_loader_and_attributes(
            &identifier.to_string_lossy(),
            loader,
            Some(claims),
        )
    }
}

/// The key set of a token.
enum KeySet {
    /// One set for every token.
    Single(JwkSet),
    /// The keys of each issuer, as `computeDiscoveryKeys()` caches them.
    ByIssuer(PhpArray),
}

/// The `max-age` of a `Cache-Control` header (`/max-age=(\d+)/`), as
/// `(int) $m[1]`.
fn max_age(header: &[u8]) -> Option<i64> {
    let at = header.windows(8).position(|w| w == b"max-age=")?;
    let digits: Vec<u8> = header[at + 8..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .copied()
        .collect();
    if digits.is_empty() {
        return None;
    }
    Some(
        std::str::from_utf8(&digits)
            .ok()
            .and_then(|d| d.parse().ok())
            .unwrap_or(i64::MAX),
    )
}

impl AccessTokenHandlerInterface for OidcTokenHandler {
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, Error> {
        let key_set = self.key_set()?;
        self.badge(access_token, key_set).map_err(|e| {
            if e.is_a("TypeError") {
                return e;
            }
            if let Some(logger) = &self.logger {
                logger.error(
                    "An error occurred while decoding and validating the token.",
                    vec![
                        ("error".to_owned(), ContextValue::from(e.message.as_str())),
                        (
                            "exception".to_owned(),
                            ContextValue::from(class_of(&e).as_str()),
                        ),
                        ("trace".to_owned(), ContextValue::from("")),
                    ],
                );
            }
            invalid_credentials(e)
        })
    }
}
