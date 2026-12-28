//! `hash_hmac()` and `hash_equals()`, for this component's own parser and
//! the bridges' request parsers.
//!
//! Upstream: none

use hmac::{Hmac, KeyInit, Mac};
use php2rs_compatibility_tools::value::Thrown;
use subtle::ConstantTimeEq;

/// `hash_hmac($algo, $data, $key)`: lowercase hexadecimal.
///
/// # Errors
///
/// PHP's `ValueError` for an unknown algorithm.
pub fn hash_hmac(algo: &str, data: &[u8], key: &[u8]) -> Result<Vec<u8>, Thrown> {
    let raw = hash_hmac_binary(algo, data, key)?;
    let mut hex = Vec::with_capacity(raw.len() * 2);
    for byte in raw {
        hex.extend_from_slice(format!("{byte:02x}").as_bytes());
    }
    Ok(hex)
}

/// `hash_hmac($algo, $data, $key, true)`: the raw bytes.
///
/// # Errors
///
/// PHP's `ValueError` for an unknown algorithm.
pub fn hash_hmac_binary(algo: &str, data: &[u8], key: &[u8]) -> Result<Vec<u8>, Thrown> {
    fn mac<M: Mac + KeyInit>(data: &[u8], key: &[u8]) -> Vec<u8> {
        // HMAC takes keys of any length.
        let Ok(mut mac) = <M as KeyInit>::new_from_slice(key) else {
            return Vec::new();
        };
        mac.update(data);
        mac.finalize().into_bytes().to_vec()
    }
    let raw = match algo.to_ascii_lowercase().as_str() {
        "md5" => mac::<Hmac<md5::Md5>>(data, key),
        "sha1" => mac::<Hmac<sha1::Sha1>>(data, key),
        "sha224" => mac::<Hmac<sha2::Sha224>>(data, key),
        "sha256" => mac::<Hmac<sha2::Sha256>>(data, key),
        "sha384" => mac::<Hmac<sha2::Sha384>>(data, key),
        "sha512/224" => mac::<Hmac<sha2::Sha512_224>>(data, key),
        "sha512/256" => mac::<Hmac<sha2::Sha512_256>>(data, key),
        "sha512" => mac::<Hmac<sha2::Sha512>>(data, key),
        _ => {
            return Err(Thrown::new(
                "ValueError",
                "hash_hmac(): Argument #1 ($algo) must be a valid cryptographic hashing algorithm",
                0,
            ));
        }
    };
    Ok(raw)
}

/// `$algo.'='.hash_hmac($algo, $event.$id.$body, $secret)`: the historical
/// signature of the component.
pub(crate) fn legacy_signature(
    algo: &str,
    event: &[u8],
    id: &[u8],
    body: &[u8],
    secret: &str,
) -> Result<Vec<u8>, Thrown> {
    let mut signature = format!("{algo}=").into_bytes();
    signature.extend(hash_hmac(
        algo,
        &[event, id, body].concat(),
        secret.as_bytes(),
    )?);
    Ok(signature)
}

/// `hash_equals($known, $user)`: compared in constant time.
pub fn hash_equals(known: &[u8], user: &[u8]) -> bool {
    known.len() == user.len() && bool::from(known.ct_eq(user))
}
