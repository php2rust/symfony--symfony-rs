//! PHP functions the classes of this crate call: `hash_equals()`,
//! `hash_hmac('sha256')`, and the bridge from a PSR-6 pool's errors.
//!
//! Upstream: none

#[cfg(feature = "signature")]
use hmac::{Hmac, KeyInit, Mac};
#[cfg(feature = "signature")]
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::exception::Error;

/// `hash_equals($known, $user)`: equal lengths and equal bytes, compared
/// in constant time for a given length.
pub fn hash_equals(known: &[u8], user: &[u8]) -> bool {
    known.len() == user.len() && bool::from(known.ct_eq(user))
}

/// `hash_hmac('sha256', $data, $key, true)`.
#[cfg(feature = "signature")]
pub fn hmac_sha256(data: &[u8], key: &[u8]) -> Vec<u8> {
    match <Hmac<Sha256> as KeyInit>::new_from_slice(key) {
        Ok(mut mac) => {
            mac.update(data);
            mac.finalize().into_bytes().to_vec()
        }
        // HMAC takes keys of any length.
        Err(_) => Vec::new(),
    }
}

/// What a PSR-6 pool threw, passed through.
#[expect(
    clippy::needless_pass_by_value,
    reason = "used as map_err(cache_error), which passes the error by value"
)]
pub fn cache_error(error: psr_cache::Throwable) -> Error {
    Error::php("Psr\\Cache\\InvalidArgumentException", error.to_string())
}
