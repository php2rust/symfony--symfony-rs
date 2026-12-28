//! Port of Symfony\Component\Security\Http\AccessToken\Oidc\OidcTokenHandler.php:
//! the user of a signed OIDC token (a compact JWS), its keys given or
//! discovered.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/Oidc/OidcTokenHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_cache::{CacheItemInterface, Ttl};
use psr_log::{ContextValue, LoggerInterface};
use symfony_cache_contracts::{CacheInterface, ItemInterface, METADATA_EXPIRY};
use symfony_clock::PsrClockInterface;
use symfony_http_client::contracts::HttpClientInterface;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;

use super::exception::{invalid_signature, missing_claim};
use super::jose::{
    AlgorithmManager, ClaimChecker, JwkSet, Jws, JwsVerifier, check_claims, check_header,
};
use super::jwe::{Jwe, JweDecrypter, check_jwe_header};
use super::oidc_trait::{check_discovered_endpoint, create_user};
use crate::access_token::AccessTokenHandlerInterface;
use crate::access_token::cas::cas2_handler::client_error;
use crate::authenticator::fallback_user_loader::FallbackUserLoader;
use crate::authenticator::oidc::oidc_jwks;
use crate::authenticator::passport::badge::UserBadge;
use crate::oidc::{OidcDiscovery, OidcDiscoveryOptions, invalid_argument, now, xxh128};

/// The cache item `computeDiscoveryKeys()` sets the lifetime of
/// (`ItemInterface::expiresAfter()`).
pub trait ExpiringItem {
    /// `expiresAfter($seconds)`.
    fn expires_after(&mut self, seconds: i64);

    /// `expiresAt($date)`, the date as a Unix timestamp.
    fn expires_at(&mut self, timestamp: f64);

    /// `getMetadata()[ItemInterface::METADATA_EXPIRY] ?? null`.
    fn expiry(&self) -> Option<f64>;
}

impl<I: ItemInterface> ExpiringItem for I {
    fn expires_after(&mut self, seconds: i64) {
        CacheItemInterface::expires_after(self, Some(Ttl::Seconds(seconds)));
    }

    fn expires_at(&mut self, timestamp: f64) {
        let date =
            DateTimeImmutable::create_from_format("U.u", &format!("{timestamp:.6}"), None).ok();
        CacheItemInterface::expires_at(self, date.as_ref());
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP keeps the expiry as a float"
    )]
    fn expiry(&self) -> Option<f64> {
        match self.get_metadata().get(&Key::from(METADATA_EXPIRY)) {
            Some(Value::Float(expiry)) => Some(*expiry),
            Some(Value::Int(expiry)) => Some(*expiry as f64),
            _ => None,
        }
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

    /// `get($key, $callback, INF)`: computes the value again.
    ///
    /// # Errors
    ///
    /// What the pool or the callback throws.
    fn refresh(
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
    C::Item: ItemInterface + 'static,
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

    fn refresh(
        &self,
        key: &[u8],
        callback: &mut dyn FnMut(&mut dyn ExpiringItem, &mut bool) -> DiscoveryResult,
    ) -> DiscoveryResult {
        let mut metadata = PhpArray::new();
        CacheInterface::get(
            self,
            key,
            &mut |item: &mut C::Item, save: &mut bool| callback(item, save),
            Some(f64::INFINITY),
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

/// `self::AT_JWT_TYPES`: the `typ` header values that RFC 9068 §4 accepts for
/// a JWT access token.
const AT_JWT_TYPES: [&str; 2] = ["at+jwt", "application/at+jwt"];

/// The check of the `$audience` argument of the token handler and the token
/// generator.
pub(super) fn check_audiences(
    audiences: &[String],
    method: &str,
    empty: &str,
) -> Result<(), Error> {
    if audiences.is_empty() {
        return Err(invalid_argument(format!(
            "The \"$audience\" argument of \"{method}()\" cannot be an empty list{empty}."
        )));
    }
    if audiences.iter().any(String::is_empty) {
        return Err(invalid_argument(format!(
            "The \"$audience\" argument of \"{method}()\" must be a non-empty string or a list of non-empty strings."
        )));
    }

    Ok(())
}

/// The optional arguments of `new OidcTokenHandler()`.
#[derive(Clone)]
pub struct OidcTokenHandlerOptions {
    /// `$claim`: the claim that holds the user identifier.
    pub claim: String,
    /// `$logger`.
    pub logger: Option<Arc<dyn LoggerInterface>>,
    /// `$clock`.
    pub clock: Option<Arc<dyn PsrClockInterface>>,
    /// `$allowedTimeDrift`, in seconds.
    pub allowed_time_drift: i64,
    /// `$enforceAtJwtType`: whether the `typ` header of the token must be
    /// `at+jwt` or `application/at+jwt` (RFC 9068 §4), which tells an access
    /// token apart from the ID token that the provider issues for the same
    /// audience. `None` is deprecated, and `false` in 8.2.
    pub enforce_at_jwt_type: Option<bool>,
}

impl Default for OidcTokenHandlerOptions {
    fn default() -> Self {
        Self {
            claim: "sub".to_owned(),
            logger: None,
            clock: None,
            allowed_time_drift: 0,
            enforce_at_jwt_type: None,
        }
    }
}

/// `final class OidcTokenHandler implements AccessTokenHandlerInterface,
/// ResetInterface`.
pub struct OidcTokenHandler {
    signature_algorithm: AlgorithmManager,
    signature_keyset: Option<JwkSet>,
    audiences: Vec<String>,
    issuers: Vec<String>,
    options: OidcTokenHandlerOptions,
    enforce_key_usage_verification: bool,
    discovery: Option<Discovery>,
    decryption: Option<Decryption>,
}

/// What `enableDiscovery()` sets.
struct Discovery {
    cache: Arc<dyn DiscoveryCache>,
    cache_key: String,
    providers: Vec<Provider>,
    /// Whether the keys of a discovery document only verify the tokens of the
    /// issuer that this document announces.
    bind_keys_to_issuers: bool,
}

/// One provider: its client, its document, and the issuer that the document
/// must announce (`None` for any allowed one).
struct Provider {
    client: Arc<dyn HttpClientInterface>,
    issuer: Option<String>,
    document: OidcDiscovery,
}

/// What `enableJweSupport()` sets.
struct Decryption {
    keyset: JwkSet,
    algorithms: AlgorithmManager,
    enforce: bool,
}

impl OidcTokenHandler {
    /// `new OidcTokenHandler($signatureAlgorithm, $signatureKeyset,
    /// $audience, $issuers, ...)`: the audiences are the identifiers of this
    /// resource server, one of which the `aud` of the token must name. With
    /// no issuer, the issuers that the discovery documents announce are
    /// allowed.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` without an audience, or for an empty one.
    pub fn new(
        signature_algorithm: AlgorithmManager,
        signature_keyset: Option<JwkSet>,
        audiences: Vec<String>,
        issuers: Vec<String>,
        options: OidcTokenHandlerOptions,
    ) -> Result<Self, Error> {
        const METHOD: &str =
            "Symfony\\Component\\Security\\Http\\AccessToken\\Oidc\\OidcTokenHandler::__construct";
        check_audiences(
            &audiences,
            METHOD,
            ": a resource server that answers for no identifier can accept no token",
        )?;

        if options.enforce_at_jwt_type.is_none() {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/security-http",
                b"8.2",
                format!(
                    "Not passing a value for the \"$enforceAtJwtType\" argument of \"{METHOD}()\" is deprecated, pass it explicitly; it will default to true in 9.0."
                )
                .as_bytes(),
            );
        }

        Ok(Self {
            signature_algorithm,
            signature_keyset,
            audiences,
            issuers,
            options,
            enforce_key_usage_verification: true,
            discovery: None,
            decryption: None,
        })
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
    /// $enforceKeyUsageVerification)`: a client with an issuer requires the
    /// discovery document that it fetches to announce that issuer, a trailing
    /// slash aside. With several clients or an issuer, the keys are cached by
    /// issuer below the key's `.issuer_keysets` suffix.
    pub fn enable_discovery(
        &mut self,
        cache: &Arc<dyn DiscoveryCache>,
        clients: Vec<(Option<String>, Arc<dyn HttpClientInterface>)>,
        oidc_configuration_cache_key: &str,
        enforce_key_usage_verification: bool,
    ) {
        let is_pinned = clients.iter().any(|(issuer, _)| issuer.is_some());
        // without allowed issuers, the keys of a discovery document only
        // verify the tokens of the issuer that this document announces
        let bind_keys_to_issuers = clients.len() > 1 || is_pinned || self.issuers.is_empty();
        let mut cache_key = oidc_configuration_cache_key.to_owned();
        if bind_keys_to_issuers {
            cache_key.push_str(".issuer_keysets");
        }
        if is_pinned {
            // setting or changing an expected issuer must discard the key
            // sets cached without checking it
            let issuers = PhpArray::list(
                clients
                    .iter()
                    .map(|(issuer, _)| issuer.as_deref().map_or(Value::Null, Value::from)),
            );
            let hash = xxh128(
                php2rs_compatibility_tools::value::serialize::serialize(&Value::Array(issuers))
                    .as_bytes(),
            );
            cache_key.push('.');
            cache_key.push_str(&hash[..8]);
        }

        // the discovery documents get their own cache entries: the given key
        // keeps holding the JWKS, whose lifetime the JWKS response sets
        let providers = clients
            .into_iter()
            .enumerate()
            .map(|(i, (issuer, client))| Provider {
                document: OidcDiscovery::new(
                    Arc::clone(&client),
                    Arc::clone(cache),
                    OidcDiscoveryOptions {
                        cache_key: Some(format!("{oidc_configuration_cache_key}.document.{i}")),
                        checked_endpoints: vec!["jwks_uri".to_owned()],
                        ..OidcDiscoveryOptions::default()
                    },
                ),
                client,
                issuer,
            })
            .collect();
        self.discovery = Some(Discovery {
            cache: Arc::clone(cache),
            cache_key,
            providers,
            bind_keys_to_issuers,
        });
        self.enforce_key_usage_verification = enforce_key_usage_verification;
    }

    /// `reset()`.
    pub fn reset(&self) {
        for provider in self.providers() {
            provider.document.reset();
        }
    }

    fn providers(&self) -> &[Provider] {
        self.discovery
            .as_ref()
            .map_or(&[], |discovery| discovery.providers.as_slice())
    }

    /// `$enforceKeyUsageVerification`, which upstream's tests read by
    /// reflection.
    pub const fn enforce_key_usage_verification(&self) -> bool {
        self.enforce_key_usage_verification
    }

    /// The key set for a token (the given one, or the discovered keys, by
    /// issuer when they are bound to them), and the allowed issuers.
    fn key_set(&self) -> Result<(KeySet, Vec<String>), Error> {
        let Some(discovery) = self
            .discovery
            .as_ref()
            .filter(|discovery| !discovery.providers.is_empty())
        else {
            return self
                .signature_keyset
                .clone()
                .map(|keyset| (KeySet::Single(keyset), self.issuers.clone()))
                .ok_or_else(|| {
                    Error::php(
                        "LogicException",
                        "You cannot use the \"oidc\" token handler without JWKSet nor \"discovery\". Please configure JWKSet in the constructor, or call \"enableDiscovery\" method.",
                    )
                });
        };
        let keys = discovery
            .cache
            .get(discovery.cache_key.as_bytes(), &mut |item, _save| {
                self.compute_discovery_keys(item).map_err(to_cache_error)
            })
            .map_err(|e| from_cache_error(&e))?;
        if discovery.bind_keys_to_issuers {
            let keys = match keys {
                Value::Array(keys) => keys,
                _ => PhpArray::new(),
            };
            let issuers = if self.issuers.is_empty() {
                keys.keys()
                    .map(|issuer| String::from_utf8_lossy(&issuer.bytes()).into_owned())
                    .collect()
            } else {
                self.issuers.clone()
            };

            return Ok((KeySet::ByIssuer(keys), issuers));
        }
        let mut data = PhpArray::new();
        data.insert("keys", keys);

        Ok((
            KeySet::Single(JwkSet::create_from_key_data(&data)?),
            self.issuers.clone(),
        ))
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
        let Some(discovery) = self
            .discovery
            .as_ref()
            .filter(|discovery| !discovery.providers.is_empty())
        else {
            return Err(Error::php(
                "LogicException",
                "No OIDC discovery client configured.",
            ));
        };
        self.discover(discovery, item).map_err(|e| {
            if let Some(logger) = &self.options.logger {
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

    /// The issuer that a discovery document announces, checked against the
    /// expected one and the allowed ones.
    fn announced_issuer(
        &self,
        configuration: &PhpArray,
        expected_issuer: Option<&str>,
    ) -> Result<String, Error> {
        let runtime = |message: String| Error::php("RuntimeException", message);
        let announced = configuration.get(&Key::from("issuer"));
        let issuer = match announced {
            Some(Value::String(issuer)) => Some(issuer.to_string_lossy().into_owned()),
            _ => None,
        };
        let shown = || {
            issuer
                .clone()
                .unwrap_or_else(|| announced.unwrap_or(&Value::Null).debug_type())
        };

        if let Some(expected) = expected_issuer
            && issuer.as_deref().map(|issuer| issuer.trim_end_matches('/'))
                != Some(expected.trim_end_matches('/'))
        {
            return Err(runtime(format!(
                "The OIDC provider announced the issuer \"{}\", which does not match the expected issuer \"{expected}\".",
                shown()
            )));
        }

        let is_allowed = issuer.as_ref().is_some_and(|issuer| {
            if self.issuers.is_empty() {
                !issuer.is_empty()
            } else {
                self.issuers.contains(issuer)
            }
        });
        if !is_allowed {
            return Err(runtime(format!(
                "The OIDC provider announced the issuer \"{}\", which is not allowed.",
                shown()
            )));
        }

        Ok(shown())
    }

    fn discover(&self, discovery: &Discovery, item: &mut dyn ExpiringItem) -> Result<Value, Error> {
        // the ".well-known" requests are sent first, so that they travel
        // concurrently: the responses are lazy, and only consumed by
        // get_configuration() below
        for provider in &discovery.providers {
            provider.document.prefetch()?;
        }

        let mut options = PhpArray::new();
        options.insert("max_redirects", Value::Int(0));
        let mut jwk_set_responses: Vec<(String, _)> = Vec::new();
        for provider in &discovery.providers {
            let configuration = provider.document.get_configuration()?;
            let mut issuer = String::new();

            if discovery.bind_keys_to_issuers {
                issuer = self.announced_issuer(&configuration, provider.issuer.as_deref())?;

                // a provider claiming the issuer of another one would get
                // its keys trusted for that issuer
                if jwk_set_responses.iter().any(|(known, _)| *known == issuer) {
                    return Err(Error::php(
                        "RuntimeException",
                        format!(
                            "The OIDC issuer \"{issuer}\" is announced by more than one discovery document."
                        ),
                    ));
                }
            }

            // the scheme was checked against the URL that served the document
            // before the configuration was cached
            let jwks_uri = check_discovered_endpoint(
                configuration.get(&Key::from("jwks_uri")),
                "jwks_uri",
                None,
            )?;

            let response = provider
                .client
                .request("GET", jwks_uri.as_bytes(), options.clone())
                .map_err(|e| client_error(&e))?;
            jwk_set_responses.push((issuer, response));
        }

        let mut discovered_keys = PhpArray::new();
        let mut min_ttl: Option<i64> = None;
        for (issuer, response) in jwk_set_responses {
            let (keys, current_ttl) = oidc_jwks::from_response(
                &response,
                self.enforce_key_usage_verification,
                self.options.clock.as_ref(),
            )?;

            // Default to 1 hour when the provider advertises no TTL
            let current_ttl = current_ttl.filter(|ttl| *ttl != 0).unwrap_or(3600);

            // Apply the lowest TTL found to ensure all keys in the set are
            // still valid
            min_ttl = Some(min_ttl.map_or(current_ttl, |min| min.min(current_ttl)));

            discovered_keys.insert(
                Key::from_bytes(issuer.as_bytes()),
                Value::Array(PhpArray::list(keys)),
            );
        }

        item.expires_after(min_ttl.unwrap_or(3600).min(oidc_jwks::MAX_TTL));

        Ok(if discovery.bind_keys_to_issuers {
            Value::Array(discovered_keys)
        } else {
            discovered_keys
                .get(&Key::from(""))
                .cloned()
                .unwrap_or_else(|| Value::Array(PhpArray::new()))
        })
    }

    /// `loadAndVerifyJws($accessToken, $jwkset)`: the token's claims.
    fn load_and_verify_jws(&self, access_token: &str, key_set: KeySet) -> Result<Value, Error> {
        // Decode the token
        let jws_verifier = JwsVerifier::new(self.signature_algorithm.clone());
        let jws = Jws::unserialize(access_token.as_bytes())?;

        let claims = jws
            .get_payload()
            .and_then(|payload| {
                php2rs_compatibility_tools::value::json::decode_assoc(
                    payload.as_bytes(),
                    512,
                    false,
                )
                .ok()
            })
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
        let algorithms = self.signature_algorithm.list();
        if self.options.enforce_at_jwt_type.unwrap_or(false) {
            check_header(&jws, &algorithms, Some(&AT_JWT_TYPES), &["typ"])?;
        } else {
            check_header(&jws, &algorithms, None, &[])?;
        }

        Ok(claims)
    }

    /// `decryptIfNeeded($accessToken)`: the payload of an encrypted token,
    /// or the token itself.
    fn decrypt_if_needed(&self, access_token: &str) -> Result<String, Error> {
        let Some(decryption) = &self.decryption else {
            if let Some(logger) = &self.options.logger {
                logger.debug(
                    "The encrypted tokens (JWE) are not supported. Skipping.",
                    Vec::new(),
                );
            }
            return Ok(access_token.to_owned());
        };
        let decrypted = (|| -> Result<String, Error> {
            let jwe = Jwe::unserialize(access_token.as_bytes())?;
            check_jwe_header(
                &jwe,
                &decryption.algorithms.list(),
                now(self.options.clock.as_ref()),
                self.options.allowed_time_drift,
            )?;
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
                    if let Some(logger) = &self.options.logger {
                        logger.debug(
                            "An error occurred while decrypting the token.",
                            vec![
                                ("error".to_owned(), ContextValue::from(e.message.as_str())),
                                ("trace".to_owned(), ContextValue::from("")),
                            ],
                        );
                    }
                    return Err(bad_credentials("Encrypted token is required.").with_previous(e));
                }
                if let Some(logger) = &self.options.logger {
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

    /// The `try` block of `getUserBadgeFrom()`.
    fn badge(
        &self,
        access_token: &str,
        key_set: KeySet,
        issuers: &[String],
    ) -> Result<UserBadge, Error> {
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
        check_claims(
            &claims,
            &[
                ClaimChecker::IssuedAt,
                ClaimChecker::NotBefore,
                ClaimChecker::ExpirationTime,
                ClaimChecker::AnyAudience(&self.audiences),
                ClaimChecker::Issuer(issuers),
            ],
            &["iat", "exp", "aud", "iss"],
            now(self.options.clock.as_ref()),
            self.options.allowed_time_drift,
        )?;

        let identifier = claims
            .get(&Key::from(self.options.claim.as_str()))
            .filter(|value| value.is_truthy())
            .cloned()
            .ok_or_else(|| {
                missing_claim(&format!("\"{}\" claim not found.", self.options.claim))
            })?;
        let identifier = php2rs_compatibility_tools::value::ops::to_string(&identifier)
            .map_err(Error::thrown)?;

        // UserLoader argument can be overridden by a UserProvider on
        // AccessTokenAuthenticator::authenticate
        let loader_claims = claims.clone();
        let claim = self.options.claim.clone();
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

impl AccessTokenHandlerInterface for OidcTokenHandler {
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, Error> {
        let (key_set, issuers) = self.key_set()?;
        self.badge(access_token, key_set, &issuers).map_err(|e| {
            if e.is_a("TypeError") {
                return e;
            }
            if let Some(logger) = &self.options.logger {
                logger.debug(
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
