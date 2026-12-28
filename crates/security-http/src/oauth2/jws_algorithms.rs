//! Port of Symfony\Component\Security\Http\OAuth2\JwsAlgorithms.php:
//! the signature algorithms of an `OAuth2` client, by their JWA name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http OAuth2/JwsAlgorithms.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_security_core::Error;

use crate::access_token::oidc::jose::{
    Es256, Es384, Es512, Hs256, Hs384, Hs512, Jwk, Ps256, Ps384, Ps512, Rs256, Rs384, Rs512,
    SignatureAlgorithm,
};
use crate::oidc::invalid_argument;

/// `JwsAlgorithms::ASYMMETRIC`'s names, in upstream's order.
pub const ASYMMETRIC: [&str; 9] = [
    "RS256", "RS384", "RS512", "ES256", "ES384", "ES512", "PS256", "PS384", "PS512",
];

/// `JwsAlgorithms::MAC`'s names.
pub const MAC: [&str; 3] = ["HS256", "HS384", "HS512"];

/// `JwsAlgorithms::CURVES`: the curve that each ECDSA algorithm signs with
/// (RFC 7518, Section 3.4).
pub const CURVES: [(&str, &str); 3] = [("ES256", "P-256"), ("ES384", "P-384"), ("ES512", "P-521")];

/// `new (JwsAlgorithms::ASYMMETRIC[$name])()`; `None` for another name.
pub fn asymmetric(name: &str) -> Option<Arc<dyn SignatureAlgorithm>> {
    Some(match name {
        "RS256" => Arc::new(Rs256),
        "RS384" => Arc::new(Rs384),
        "RS512" => Arc::new(Rs512),
        "ES256" => Arc::new(Es256),
        "ES384" => Arc::new(Es384),
        "ES512" => Arc::new(Es512),
        "PS256" => Arc::new(Ps256),
        "PS384" => Arc::new(Ps384),
        "PS512" => Arc::new(Ps512),
        _ => return None,
    })
}

/// `new (JwsAlgorithms::MAC[$name])()`; `None` for another name.
pub fn mac(name: &str) -> Option<Arc<dyn SignatureAlgorithm>> {
    Some(match name {
        "HS256" => Arc::new(Hs256),
        "HS384" => Arc::new(Hs384),
        "HS512" => Arc::new(Hs512),
        _ => return None,
    })
}

/// `is_string($value) ? $value : get_debug_type($value)` of a key's parameter.
fn shown(key: &Jwk, parameter: &str) -> String {
    key.string(parameter).unwrap_or_else(|| {
        key.get(parameter)
            .map_or_else(|_| "null".to_owned(), Value::debug_type)
    })
}

/// `JwsAlgorithms::checkKey($key, $algorithm)`.
///
/// # Errors
///
/// `\InvalidArgumentException` when the key cannot be used with that
/// algorithm.
pub fn check_key(key: &Jwk, algorithm: &dyn SignatureAlgorithm) -> Result<(), Error> {
    let name = algorithm.name();
    let allowed = algorithm.allowed_key_types();
    if !key
        .string("kty")
        .is_some_and(|key_type| allowed.contains(&key_type.as_str()))
    {
        return Err(invalid_argument(format!(
            "The \"{name}\" algorithm signs with a key of the \"{}\" type, and the given JWK is of the \"{}\" type.",
            allowed.join("\" or \""),
            shown(key, "kty")
        )));
    }

    let Some((_, curve)) = CURVES.iter().find(|(algorithm, _)| *algorithm == name) else {
        return Ok(());
    };
    if key.string("crv").as_deref() != Some(curve) {
        return Err(invalid_argument(format!(
            "The \"{name}\" algorithm signs with a key on the \"{curve}\" curve (RFC 7518, Section 3.4), and the given JWK is on the \"{}\" curve.",
            shown(key, "crv")
        )));
    }

    Ok(())
}
