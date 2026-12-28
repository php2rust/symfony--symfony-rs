//! Port of Symfony\Component\Security\Http\AccessToken\OAuth2\Oauth2TokenHandler.php:
//! the user of an access token, from the authorization server's
//! introspection endpoint (RFC 7662), whose response may be a signed JWT
//! (RFC 9701).
//!
//! The members that qualify the token are confronted with what this resource
//! server expects before a user badge is built from them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/OAuth2/Oauth2TokenHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, filter_var,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_log::{ContextValue, LoggerInterface};
use sha2::Digest as _;
use symfony_clock::PsrClockInterface;
use symfony_http_client::contracts::HttpClientInterface;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;
use symfony_security_core::user::oauth2_user::OAuth2User;
use symfony_string::{AbstractString, u};

use crate::access_token::AccessTokenHandlerInterface;
use crate::access_token::cas::cas2_handler::client_error;
use crate::access_token::oidc::jose::{
    AlgorithmManager, ClaimChecker, JwkSet, Jws, JwsVerifier, check_claims, check_header,
    matches_audience,
};
use crate::access_token::oidc::oidc_token_handler::{
    DiscoveryCache, ExpiringItem, from_cache_error, to_cache_error,
};
use crate::authenticator::fallback_user_loader::FallbackUserLoader;
use crate::authenticator::oidc::oidc_id_token::is_numeric;
use crate::authenticator::oidc::oidc_jwks;
use crate::authenticator::passport::badge::UserBadge;
use crate::oidc::{OidcDiscovery, OidcDiscoveryOptions, bin2hex, invalid_argument, logic, now};

/// The media type of a JWT introspection response (RFC 9701 §5).
const JWT_RESPONSE_MEDIA_TYPE: &str = "application/token-introspection+jwt";

/// The `typ` headers of a JWT introspection response: RFC 7515 §4.1.9 lets
/// the `application/` prefix be omitted.
const JWT_RESPONSE_TYPES: [&str; 2] = [
    "token-introspection+jwt",
    "application/token-introspection+jwt",
];

/// The well-known path of the OAuth 2.0 authorization server metadata (RFC
/// 8414 §3).
const METADATA_PATH: &str = "/.well-known/oauth-authorization-server";

/// The optional arguments of `new Oauth2TokenHandler()`.
#[derive(Clone, Default)]
pub struct Oauth2TokenHandlerOptions {
    /// `$logger`.
    pub logger: Option<Arc<dyn LoggerInterface>>,
    /// `$audiences`: the identifiers of this resource server, one of which
    /// the `aud` of the response must name; empty to skip that check.
    pub audiences: Vec<String>,
    /// `$issuer`: checked against the `iss` of the response; `None` to skip
    /// that check.
    pub issuer: Option<String>,
    /// `$claim`: the claim that holds the user identifier; `None` to read
    /// `sub` and fall back to `username`.
    pub claim: Option<String>,
    /// `$clock`.
    pub clock: Option<Arc<dyn PsrClockInterface>>,
    /// `$allowedTimeDrift`, in seconds, on the `iat`, `nbf` and `exp`.
    pub allowed_time_drift: i64,
}

/// What `enableCache()` sets.
struct IntrospectionCache {
    cache: Arc<dyn DiscoveryCache>,
    key_prefix: String,
    ttl: i64,
}

/// What `enableSignedResponse()` sets.
struct SignedResponse {
    algorithms: AlgorithmManager,
    keyset: Option<JwkSet>,
    enforce: bool,
}

/// What `enableSignedResponseDiscovery()` sets.
struct Metadata {
    document: OidcDiscovery,
    cache: Arc<dyn DiscoveryCache>,
    cache_key: String,
    client: Arc<dyn HttpClientInterface>,
}

/// `final class Oauth2TokenHandler` (`@internal`).
pub struct Oauth2TokenHandler {
    client: Arc<dyn HttpClientInterface>,
    options: Oauth2TokenHandlerOptions,
    cache: Option<IntrospectionCache>,
    signed_response: Option<SignedResponse>,
    metadata: Option<Metadata>,
}

fn bad_credentials(message: impl Into<String>) -> Error {
    Error::new(Class::BadCredentials, message)
}

/// `$claims[$name] ?? null`.
fn claim(claims: &PhpArray, name: &str) -> Value {
    claims.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

/// `metadataUrl($issuer)`: the well-known path is inserted between the host
/// and the path of the issuer (RFC 8414 §3).
fn metadata_url(issuer: &str) -> Result<String, Error> {
    let parts =
        php2rs_compatibility_tools::value::url::parse_url(issuer.trim_end_matches('/').as_bytes());
    let text = |part: &[u8]| String::from_utf8_lossy(part).into_owned();
    if let Some(parts) = parts
        && let (Some(scheme), Some(host)) = (&parts.scheme, &parts.host)
    {
        return Ok(format!(
            "{}://{}{}{METADATA_PATH}{}",
            text(scheme),
            text(host),
            parts
                .port
                .map_or_else(String::new, |port| format!(":{port}")),
            text(parts.path.as_deref().unwrap_or_default())
        ));
    }

    Err(logic(format!(
        "The \"issuer\" of the authorization server must be an absolute URL to read its metadata, \"{issuer}\" given."
    )))
}

impl Oauth2TokenHandler {
    /// `new Oauth2TokenHandler($client, ...)`: the base URI of the client is
    /// the introspection endpoint, and its options carry the credentials of
    /// this resource server.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an empty audience.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        options: Oauth2TokenHandlerOptions,
    ) -> Result<Self, Error> {
        if options.audiences.iter().any(String::is_empty) {
            return Err(invalid_argument(
                "The \"$audiences\" argument of \"Symfony\\Component\\Security\\Http\\AccessToken\\OAuth2\\Oauth2TokenHandler::__construct()\" must be a non-empty string or a list of non-empty strings.",
            ));
        }

        Ok(Self {
            client,
            options,
            cache: None,
            signed_response: None,
            metadata: None,
        })
    }

    /// `enableCache($cache, $cacheKeyPrefix, $ttl)`: caches the responses of
    /// active tokens, for at most `ttl` seconds (60 by default in PHP) and
    /// never after the `exp` that the authorization server reported. An
    /// entry is keyed by the digest of the token.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for a lifetime that is not positive.
    pub fn enable_cache(
        &mut self,
        cache: Arc<dyn DiscoveryCache>,
        cache_key_prefix: &str,
        ttl: i64,
    ) -> Result<(), Error> {
        if ttl <= 0 {
            return Err(invalid_argument(format!(
                "The introspection cache lifetime must be a positive number of seconds, {ttl} given."
            )));
        }

        self.cache = Some(IntrospectionCache {
            cache,
            key_prefix: cache_key_prefix.to_owned(),
            ttl,
        });

        Ok(())
    }

    /// `enableSignedResponse($algorithms, $keyset, $enforce)`: asks for a
    /// JWT introspection response, and verifies its signature (RFC 9701).
    /// `enforce` (`true` by default in PHP) refuses a plain JSON response.
    pub fn enable_signed_response(
        &mut self,
        algorithms: AlgorithmManager,
        keyset: Option<JwkSet>,
        enforce: bool,
    ) {
        self.signed_response = Some(SignedResponse {
            algorithms,
            keyset,
            enforce,
        });
    }

    /// `enableSignedResponseDiscovery($cache, $client, $cacheKey)`: reads the
    /// keys that the response is verified against from the authorization
    /// server's metadata (RFC 8414).
    ///
    /// # Errors
    ///
    /// `\LogicException` without an issuer, or for one that is no absolute
    /// URL.
    pub fn enable_signed_response_discovery(
        &mut self,
        cache: Arc<dyn DiscoveryCache>,
        client: Arc<dyn HttpClientInterface>,
        cache_key: &str,
    ) -> Result<(), Error> {
        let Some(issuer) = &self.options.issuer else {
            return Err(logic(
                "The \"issuer\" of the authorization server is required to read its metadata, since RFC 8414 §3 derives the metadata URL from it.",
            ));
        };

        let document = OidcDiscovery::new(
            Arc::clone(&client),
            Arc::clone(&cache),
            OidcDiscoveryOptions {
                open_id_configuration_url: metadata_url(issuer)?,
                issuer: Some(issuer.clone()),
                cache_key: Some(format!("{cache_key}.document")),
                checked_endpoints: vec!["jwks_uri".to_owned()],
                ..OidcDiscoveryOptions::default()
            },
        );
        self.metadata = Some(Metadata {
            document,
            cache,
            cache_key: cache_key.to_owned(),
            client,
        });

        Ok(())
    }

    /// `reset()`.
    pub fn reset(&self) {
        if let Some(metadata) = &self.metadata {
            metadata.document.reset();
        }
    }

    fn now(&self) -> i64 {
        now(self.options.clock.as_ref())
    }

    /// The `try` block of `getUserBadgeFrom()`. RFC 7662 §2.2 guarantees a
    /// single member on an inactive token, `active`, so it is the first one
    /// read, and it is compared to `true`.
    fn badge(&self, access_token: &str) -> Result<UserBadge, Error> {
        let (claims, is_signed) = self.introspect(access_token)?;
        if claim(&claims, "active") != Value::Bool(true) {
            return Err(bad_credentials(
                "The claim \"active\" was not found on the authorization server response or is set to false.",
            ));
        }

        self.verify_claims(&claims, is_signed)?;
        let identifier = self.get_user_identifier(&claims)?;

        let loader_claims = claims.clone();
        UserBadge::with_fallback_loader_and_attributes(
            &identifier,
            FallbackUserLoader::new(move |_: &str, _: Option<&PhpArray>| {
                create_user(&loader_claims).map(|user| Some(user.into_ref()))
            }),
            Some(claims),
        )
    }

    /// `introspect($accessToken)`: the members of the response, from the
    /// cache when one is enabled, and whether they were read from a signed
    /// response.
    fn introspect(&self, access_token: &str) -> Result<(PhpArray, bool), Error> {
        let Some(cache) = &self.cache else {
            return self.request_introspection(access_token);
        };

        let key = format!(
            "{}{}",
            cache.key_prefix,
            bin2hex(&sha2::Sha256::digest(access_token.as_bytes()))
        );
        let response = cache
            .cache
            .get(key.as_bytes(), &mut |item, save| {
                let (claims, is_signed) = self
                    .request_introspection(access_token)
                    .map_err(to_cache_error)?;

                let mut ttl = cache.ttl;
                if let Some(exp) = claims.get(&Key::from("exp")).filter(|exp| is_numeric(exp)) {
                    ttl = ttl.min(
                        php2rs_compatibility_tools::value::ops::to_int(exp)
                            .saturating_sub(self.now()),
                    );
                }

                *save = ttl > 0 && claim(&claims, "active") == Value::Bool(true);
                item.expires_after(ttl.max(1));

                let mut response = PhpArray::new();
                response.insert("claims", Value::Array(claims));
                response.insert("signed", Value::Bool(is_signed));
                Ok(Value::Array(response))
            })
            .map_err(|e| from_cache_error(&e))?;

        let Value::Array(response) = response else {
            return Ok((PhpArray::new(), false));
        };
        let claims = match claim(&response, "claims") {
            Value::Array(claims) => claims,
            _ => PhpArray::new(),
        };

        Ok((claims, claim(&response, "signed").is_truthy()))
    }

    /// The signature algorithms and whether a signed response is required,
    /// when signed responses are verified (`verifiesSignedResponses()`).
    fn verified_responses(&self) -> Option<(AlgorithmManager, bool)> {
        let has_keys = self.metadata.is_some()
            || self
                .signed_response
                .as_ref()
                .is_some_and(|signed| signed.keyset.is_some());
        has_keys.then(|| {
            self.signed_response.as_ref().map_or_else(
                || (AlgorithmManager::new(Vec::new()), true),
                |signed| (signed.algorithms.clone(), signed.enforce),
            )
        })
    }

    /// `requestIntrospection($accessToken)`. The response headers are read
    /// before its body, so that the payload of a 4xx or a 5xx is never
    /// mistaken for an introspection response.
    fn request_introspection(&self, access_token: &str) -> Result<(PhpArray, bool), Error> {
        let verified = self.verified_responses();
        let accept = match &verified {
            None => "application/json".to_owned(),
            Some((_, true)) => JWT_RESPONSE_MEDIA_TYPE.to_owned(),
            Some((_, false)) => format!("{JWT_RESPONSE_MEDIA_TYPE}, application/json"),
        };

        let mut headers = PhpArray::new();
        headers.insert("Accept", Value::from(accept));
        let mut body = PhpArray::new();
        body.insert("token", Value::from(access_token));
        body.insert("token_type_hint", Value::from("access_token"));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("body", Value::Array(body));
        options.insert("max_redirects", Value::Int(0));
        let response = self
            .client
            .request("POST", b"", options)
            .map_err(|e| client_error(&e))?;

        let headers = response.get_headers(true).map_err(|e| client_error(&e))?;
        let content_type = match headers.get(&Key::from("content-type")) {
            Some(Value::Array(values)) => values
                .get(&Key::Int(0))
                .and_then(Value::to_php_string)
                .unwrap_or_default()
                .to_string_lossy()
                .split(';')
                .next()
                .unwrap_or_default()
                .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
                .to_ascii_lowercase(),
            _ => String::new(),
        };

        if content_type == JWT_RESPONSE_MEDIA_TYPE {
            let Some((algorithms, _)) = verified else {
                return Err(bad_credentials(
                    "The authorization server returned a JWT introspection response, which this resource server is not configured to verify.",
                ));
            };
            let content = response.get_content(true).map_err(|e| client_error(&e))?;

            return Ok((
                self.verify_signed_response(content.as_bytes(), &algorithms)?,
                true,
            ));
        }

        if matches!(verified, Some((_, true))) {
            return Err(bad_credentials(format!(
                "A signed introspection response is required, but the authorization server answered with \"{}\".",
                if content_type.is_empty() || content_type == "0" {
                    "no content type"
                } else {
                    &content_type
                }
            )));
        }

        Ok((
            response.to_array(true).map_err(|e| client_error(&e))?,
            false,
        ))
    }

    /// `resolveSignatureKeyset()`: the configured keys, or those at the
    /// `jwks_uri` that the metadata announces.
    fn resolve_signature_keyset(&self) -> Result<JwkSet, Error> {
        if let Some(keyset) = self
            .signed_response
            .as_ref()
            .and_then(|signed| signed.keyset.as_ref())
        {
            return Ok(keyset.clone());
        }
        let Some(metadata) = &self.metadata else {
            return Ok(JwkSet::default());
        };

        let keys = metadata
            .cache
            .get(metadata.cache_key.as_bytes(), &mut |item, _| {
                self.compute_metadata_keys(metadata, item)
                    .map_err(to_cache_error)
            })
            .map_err(|e| from_cache_error(&e))?;
        let mut data = PhpArray::new();
        data.insert("keys", keys);

        JwkSet::create_from_key_data(&data)
    }

    /// `computeMetadataKeys($item)`.
    fn compute_metadata_keys(
        &self,
        metadata: &Metadata,
        item: &mut dyn ExpiringItem,
    ) -> Result<Value, Error> {
        let jwks_uri = claim(&metadata.document.get_configuration()?, "jwks_uri");
        let mut options = PhpArray::new();
        options.insert("max_redirects", Value::Int(0));
        let response = metadata
            .client
            .request(
                "GET",
                jwks_uri.to_php_string().unwrap_or_default().as_bytes(),
                options,
            )
            .map_err(|e| client_error(&e))?;
        let (keys, ttl) = oidc_jwks::from_response(&response, true, self.options.clock.as_ref())?;
        item.expires_after(
            ttl.filter(|ttl| *ttl != 0)
                .unwrap_or(3600)
                .min(oidc_jwks::MAX_TTL),
        );

        Ok(Value::Array(PhpArray::list(keys)))
    }

    /// `verifySignedResponse($jwt)`: the members that a JWT introspection
    /// response wraps. RFC 9701 §8.1 rests on the `typ` header and on the
    /// nesting of the members to keep an access token or an ID token of the
    /// same issuer from being passed off as an introspection response.
    fn verify_signed_response(
        &self,
        jwt: &[u8],
        algorithms: &AlgorithmManager,
    ) -> Result<PhpArray, Error> {
        let jws = Jws::unserialize(jwt).map_err(|e| {
            bad_credentials("The introspection response is not a valid JWT.").with_previous(e)
        })?;

        let keyset = self.resolve_signature_keyset()?;
        if !JwsVerifier::new(algorithms.clone()).verify(&jws, &keyset)? {
            return Err(bad_credentials(
                "The signature of the introspection response is invalid.",
            ));
        }

        check_header(
            &jws,
            &algorithms.list(),
            Some(&JWT_RESPONSE_TYPES),
            &["alg", "typ"],
        )?;

        let payload = jws
            .get_payload()
            .map_or_default(|payload| payload.as_bytes().to_vec());
        let payload = php2rs_compatibility_tools::value::json::decode_assoc(&payload, 512, false)
            .map_err(|e| {
            bad_credentials("The payload of the introspection response is not valid JSON.")
                .with_previous(Error::php("JsonException", e.to_string()))
        })?;
        let Value::Array(payload) = payload else {
            return Err(bad_credentials(
                "The payload of the introspection response is not a JSON object.",
            ));
        };

        let issuers: Vec<String> = self.options.issuer.iter().cloned().collect();
        let mut checkers = vec![ClaimChecker::IssuedAt];
        if !issuers.is_empty() {
            checkers.push(ClaimChecker::Issuer(&issuers));
        }
        if !self.options.audiences.is_empty() {
            checkers.push(ClaimChecker::AnyAudience(&self.options.audiences));
        }
        check_claims(
            &payload,
            &checkers,
            &["iss", "aud", "iat", "token_introspection"],
            self.now(),
            self.options.allowed_time_drift,
        )?;

        match claim(&payload, "token_introspection") {
            Value::Array(claims) => Ok(claims),
            _ => Err(bad_credentials(
                "The \"token_introspection\" claim of the introspection response is not a JSON object.",
            )),
        }
    }

    /// `verifyClaims($claims, $signed)`. The dates are only verified when the
    /// response carries them. The issuer and the audience must be there when
    /// this resource server declares which ones it expects, except in a
    /// signed response, whose top level was already checked.
    fn verify_claims(&self, claims: &PhpArray, is_signed: bool) -> Result<(), Error> {
        let now = self.now();
        let drift = self.options.allowed_time_drift;

        if read_timestamp(claims, "exp")?.is_some_and(|exp| exp <= now.saturating_sub(drift)) {
            return Err(bad_credentials(
                "The token reported by the authorization server has expired.",
            ));
        }
        if read_timestamp(claims, "nbf")?.is_some_and(|nbf| nbf > now.saturating_add(drift)) {
            return Err(bad_credentials(
                "The token reported by the authorization server is not valid yet.",
            ));
        }
        if read_timestamp(claims, "iat")?.is_some_and(|iat| iat > now.saturating_add(drift)) {
            return Err(bad_credentials(
                "The token reported by the authorization server was issued in the future.",
            ));
        }

        let iss = claim(claims, "iss");
        if let Some(issuer) = &self.options.issuer
            && (!is_signed || !iss.is_null())
        {
            let given = match &iss {
                Value::String(iss) => iss.as_bytes(),
                _ => b"",
            };
            if !matches!(iss, Value::String(_)) || given != issuer.as_bytes() {
                return Err(bad_credentials(format!(
                    "The token was issued by \"{}\", where \"{issuer}\" was expected.",
                    String::from_utf8_lossy(given)
                )));
            }
        }

        let aud = claim(claims, "aud");
        let audiences = &self.options.audiences;
        if !audiences.is_empty()
            && (!is_signed || !aud.is_null())
            && !matches_audience(audiences, &aud)
        {
            return Err(bad_credentials(format!(
                "The token is not intended for any of the audiences \"{}\".",
                audiences.join("\", \"")
            )));
        }

        Ok(())
    }

    /// `getUserIdentifier($claims)`.
    fn get_user_identifier(&self, claims: &PhpArray) -> Result<String, Error> {
        if let Some(name) = &self.options.claim {
            return read_identifier(claims, name).ok_or_else(|| {
                bad_credentials(format!(
                    "\"{name}\" claim not found on the authorization server response."
                ))
            });
        }

        read_identifier(claims, "sub")
            .or_else(|| read_identifier(claims, "username"))
            .ok_or_else(|| {
                bad_credentials(
                    "\"sub\" and \"username\" claims not found on the authorization server response. At least one is required.",
                )
            })
    }
}

/// `readTimestamp($claims, $claim)`: a date member of the response, `None`
/// when it is absent or null.
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP compares the bound of the integers to a float"
)]
fn read_timestamp(claims: &PhpArray, name: &str) -> Result<Option<i64>, Error> {
    let value = claim(claims, name);
    if value.is_null() {
        return Ok(None);
    }
    let seconds = php2rs_compatibility_tools::value::ops::to_float(&value);
    if !is_numeric(&value) || !seconds.is_finite() || seconds.abs() >= i64::MAX as f64 {
        return Err(bad_credentials(format!(
            "The \"{name}\" claim reported by the authorization server is not a timestamp."
        )));
    }

    Ok(Some(php2rs_compatibility_tools::value::ops::to_int(&value)))
}

/// `readIdentifier($claims, $claim)`: a string that is not empty, or an
/// integer.
fn read_identifier(claims: &PhpArray, name: &str) -> Option<String> {
    match claim(claims, name) {
        Value::String(value) if !value.is_empty() => Some(value.to_string_lossy().into_owned()),
        Value::Int(value) => Some(value.to_string()),
        _ => None,
    }
}

/// `\DateTimeImmutable::createFromTimestamp($timestamp)`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the fraction is below one second, and PHP refuses no date of this range"
)]
fn date_of(timestamp: &Value) -> DateTimeImmutable {
    let float = php2rs_compatibility_tools::value::ops::to_float(timestamp);
    if float.fract() == 0.0 {
        return DateTimeImmutable::from_timestamp(
            php2rs_compatibility_tools::value::ops::to_int(timestamp),
            0,
            TimeZone::Offset(0),
        );
    }

    DateTimeImmutable::from_timestamp(
        float.floor() as i64,
        ((float - float.floor()) * 1_000_000.0).round() as u32,
        TimeZone::Offset(0),
    )
}

/// `createUser($claims)`.
fn create_user(claims: &PhpArray) -> Result<OAuth2User, Error> {
    let mut camel = PhpArray::new();
    for (name, value) in claims.iter() {
        if matches!(value, Value::Null) || matches!(value, Value::String(s) if s.is_empty()) {
            continue;
        }
        let name = match name {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        };
        let name = u(&name)
            .camel()
            .map_err(|e| Error::php("InvalidArgumentException", e.to_string()))?;
        camel.insert(name.as_str(), value.clone());
    }

    if let Some(updated_at) = camel.get(&Key::from("updatedAt")).cloned() {
        let is_number = matches!(updated_at, Value::Int(_) | Value::Float(_) | Value::Bool(_))
            || is_numeric(&updated_at);
        if !is_number {
            return Err(Error::php(
                "TypeError",
                format!(
                    "DateTimeImmutable::createFromTimestamp(): Argument #1 ($timestamp) must be of type int|float, {} given",
                    updated_at.debug_type()
                ),
            ));
        }
        let date = date_of(&updated_at);
        camel.insert("updatedAt", date.object());
    }

    // a string "false" would cast to true, so only a recognizable boolean
    // is kept, and any other value is dropped rather than turned into a
    // verified flag
    for flag in ["emailVerified", "phoneNumberVerified"] {
        let Some(value) = camel.get(&Key::from(flag)).cloned() else {
            continue;
        };
        let filtered = filter_var(
            &value,
            FILTER_VALIDATE_BOOL,
            &Value::Int(FILTER_NULL_ON_FAILURE),
        )
        .map_err(|e| Error::php("ValueError", e.to_string()))?;
        if matches!(filtered, Value::Null) {
            camel.remove(&Key::from(flag));
        } else {
            camel.insert(flag, filtered);
        }
    }

    OAuth2User::new(&camel)
}

impl AccessTokenHandlerInterface for Oauth2TokenHandler {
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, Error> {
        self.badge(access_token).map_err(|e| {
            if let Some(logger) = &self.options.logger {
                logger.error(
                    "An error occurred on the authorization server.",
                    vec![
                        ("error".to_owned(), ContextValue::from(e.message.as_str())),
                        (
                            "exception".to_owned(),
                            ContextValue::Exception(Arc::new(e.clone())),
                        ),
                        ("trace".to_owned(), ContextValue::from("")),
                    ],
                );
            }
            bad_credentials("Invalid credentials.")
                .with_code(e.code)
                .with_previous(e)
        })
    }
}
