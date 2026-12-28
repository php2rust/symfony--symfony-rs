//! Port of Symfony\Component\Security\Http\Authenticator\Oidc\OidcJwks.php:
//! the signing keys (JWKS) of an `OpenID` Connect provider, with the cache
//! lifetime that its HTTP headers give.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Oidc/OidcJwks.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_clock::PsrClockInterface;
use symfony_http_client::contracts::{HttpClientInterface, Response};
use symfony_security_core::Error;

use crate::access_token::cas::cas2_handler::client_error;
use crate::access_token::oidc::oidc_token_handler::ExpiringItem;
use crate::oidc::{authentication, now};

/// `OidcJwks::MAX_TTL`: the cache lifetime is at most 30 days, to avoid
/// keeping JWKS indefinitely.
pub const MAX_TTL: i64 = 30 * 24 * 60 * 60;

/// JWKS documents are small. This limits untrusted data retained by the
/// cache, as done for the discovery document.
const MAX_JWKS_SIZE: usize = 1024 * 1024;

/// The `max-age` of a `Cache-Control` header (`/max-age=(\d+)/`), as
/// `(int) $m[1]`.
fn max_age(header: &[u8]) -> Option<i64> {
    let (name, mut from) = (b"max-age=", 0);
    while let Some(at) = header[from..].windows(name.len()).position(|w| w == name) {
        from += at + name.len();
        let digits: String = header[from..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .map(|c| char::from(*c))
            .collect();
        if !digits.is_empty() {
            return Some(digits.parse().unwrap_or(i64::MAX));
        }
    }

    None
}

/// `strtotime($date)`; `None` for PHP's `false`.
fn strtotime(date: &[u8]) -> Option<i64> {
    php2rs_compatibility_tools::value::dateparse::strtotime(
        date,
        php2rs_compatibility_tools::value::clock::time(),
    )
    .ok()
    .flatten()
}

/// `OidcJwks::fromResponse($response, $enforceKeyUsageVerification,
/// $clock)`: the signing keys of a JWKS response, and what remains of the
/// freshness lifetime that the provider advertises (RFC 9111, Section 4.2),
/// in seconds; `None` when it advertises none or the response is stale.
///
/// With `enforce_key_usage_verification`, only the keys whose `use` is `sig`
/// or whose `key_ops` holds `sign` or `verify` are kept; without it, those
/// that say neither are kept too.
///
/// # Errors
///
/// An `AuthenticationException` when the JWKS cannot be fetched or decoded.
pub fn from_response(
    response: &Response,
    enforce_key_usage_verification: bool,
    clock: Option<&Arc<dyn PsrClockInterface>>,
) -> Result<(Vec<Value>, Option<i64>), Error> {
    let cannot_fetch = |e| {
        let e = client_error(&e);
        authentication(format!(
            "The OIDC provider JWKS could not be fetched: \"{}\"",
            e.message
        ))
        .with_previous(e)
    };
    let headers = response.get_headers(true).map_err(cannot_fetch)?;
    let payload = response.get_content(true).map_err(cannot_fetch)?;

    if payload.as_bytes().len() > MAX_JWKS_SIZE {
        return Err(authentication(
            "The OIDC provider JWKS exceeds the maximum size of 1 MiB.",
        ));
    }

    let document =
        php2rs_compatibility_tools::value::json::decode_assoc(payload.as_bytes(), 512, false)
            .map_err(|e| {
                let e = Error::php("JsonException", e.to_string());
                authentication(format!(
                    "The OIDC provider JWKS could not be fetched: invalid JSON: {}",
                    e.message
                ))
                .with_previous(e)
            })?;

    // a "keys" member that is not a list of JWK objects yields no usable key
    let keys: Vec<Value> = match &document {
        Value::Array(document) => match document.get(&Key::from("keys")) {
            Some(Value::Array(keys)) => keys
                .iter()
                .filter(|(_, key)| {
                    matches!(key, Value::Array(key) if is_signature_key(key, enforce_key_usage_verification))
                })
                .map(|(_, key)| key.clone())
                .collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };

    let first = |name: &str| -> Option<Vec<u8>> {
        match headers.get(&Key::from(name)) {
            Some(Value::Array(values)) => match values.get(&Key::Int(0)) {
                Some(Value::String(value)) => Some(value.as_bytes().to_vec()),
                _ => None,
            },
            _ => None,
        }
    };
    let now = now(clock);
    let date = first("date").and_then(|date| strtotime(&date));

    let lifetime = first("cache-control")
        .and_then(|header| max_age(&header))
        .or_else(|| {
            first("expires").map(|expires| {
                strtotime(&expires)
                    .unwrap_or(0)
                    .saturating_sub(date.filter(|date| *date != 0).unwrap_or(now))
            })
        });

    // what remains of the freshness lifetime once the current age of the
    // response is subtracted, see RFC 9111, section 4.2.3
    let age = first("age").map_or(0, |age| {
        php2rs_compatibility_tools::value::ops::to_int(&Value::string(age))
    });
    let current_age = date.map_or(0, |date| now.saturating_sub(date)).max(age);
    let ttl = lifetime
        .map(|lifetime| lifetime.saturating_sub(current_age))
        .filter(|ttl| *ttl > 0);

    Ok((keys, ttl))
}

/// `OidcJwks::fetchKeys($httpClient, $jwksUri, $item, $defaultTtl,
/// $enforceKeyUsageVerification, $clock)`: the signing keys at a JWKS URI,
/// the lifetime of the cache item set from the response headers.
///
/// # Errors
///
/// As [`from_response`], or what the request throws.
pub fn fetch_keys(
    http_client: &dyn HttpClientInterface,
    jwks_uri: &str,
    item: &mut dyn ExpiringItem,
    default_ttl: i64,
    enforce_key_usage_verification: bool,
    clock: Option<&Arc<dyn PsrClockInterface>>,
) -> Result<Vec<Value>, Error> {
    let mut options = PhpArray::new();
    options.insert("max_redirects", Value::Int(0));
    let response = http_client
        .request("GET", jwks_uri.as_bytes(), options)
        .map_err(|e| client_error(&e))?;
    let (keys, ttl) = from_response(&response, enforce_key_usage_verification, clock)?;

    item.expires_after(ttl.map_or(default_ttl, |ttl| ttl.min(MAX_TTL)));

    Ok(keys)
}

/// Whether `key_ops` holds one of the operations; `None` when the key has no
/// list of operations.
fn has_operation(jwk: &PhpArray, operations: &[&str]) -> Option<bool> {
    match jwk.get(&Key::from("key_ops")) {
        Some(Value::Array(key_ops)) => Some(key_ops.iter().any(|(_, op)| {
            op.to_php_string()
                .is_some_and(|op| operations.iter().any(|o| o.as_bytes() == op.as_bytes()))
        })),
        _ => None,
    }
}

/// The filter of `filterSignatureKeys($keys, $enforceKeyUsageVerification)`.
fn is_signature_key(jwk: &PhpArray, enforce_key_usage_verification: bool) -> bool {
    let is = |name: &str, expected: &[u8]| matches!(jwk.get(&Key::from(name)), Some(Value::String(value)) if value.as_bytes() == expected);

    // RFC 7517 makes "kty" mandatory and both it and "kid" strings. An entry
    // breaking that is unusable, and worse than useless: a single odd entry
    // would fail every login
    if !matches!(jwk.get(&Key::from("kty")), Some(Value::String(kty)) if !kty.is_empty()) {
        return false;
    }
    if !matches!(
        jwk.get(&Key::from("kid")),
        None | Some(Value::Null | Value::String(_))
    ) {
        return false;
    }

    let signs = has_operation(jwk, &["sign", "verify"]);
    if enforce_key_usage_verification {
        return is("use", b"sig") || signs.unwrap_or(false);
    }
    if is("use", b"enc") {
        return false;
    }

    let encrypts = has_operation(
        jwk,
        &[
            "encrypt",
            "decrypt",
            "wrapKey",
            "unwrapKey",
            "deriveKey",
            "deriveBits",
        ],
    );

    !encrypts.unwrap_or(false) || signs.unwrap_or(false)
}
