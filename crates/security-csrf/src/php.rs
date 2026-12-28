//! The PHP functions this component calls that php-value lacks:
//! `random_bytes()`, `hash('xxh128')`, `hash_equals()` and the
//! `rtrim(strtr(base64_encode(..), '+/', '-_'), '=')` encoding.
//!
//! Upstream: none

use crate::exception::Error;

/// `random_bytes($length)`.
///
/// # Errors
///
/// `\Random\RandomException` when the OS has no randomness to give.
pub fn random_bytes(length: usize) -> Result<Vec<u8>, Error> {
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).map_err(|e| {
        Error::Php(
            "Random\\RandomException",
            format!("Failed to generate random bytes: {e}"),
        )
    })?;
    Ok(bytes)
}

/// `hash('xxh128', $data)`: 32 lowercase hex digits.
pub fn xxh128(data: &[u8]) -> String {
    format!("{:032x}", twox_hash::XxHash3_128::oneshot(data))
}

/// `hash_equals($known, $user)`: equal lengths and equal bytes, every
/// byte compared.
pub fn hash_equals(known: &[u8], user: &[u8]) -> bool {
    known.len() == user.len()
        && known
            .iter()
            .zip(user)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// `rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=')`.
pub fn base64_uri_safe(bytes: &[u8]) -> String {
    php2rs_compatibility_tools::value::base64::encode(bytes)
        .trim_end_matches('=')
        .chars()
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect()
}

/// `base64_decode(strtr($text, '-_', '+/'))`.
pub fn base64_uri_safe_decode(text: &[u8]) -> Vec<u8> {
    let text: Vec<u8> = text
        .iter()
        .map(|&b| match b {
            b'-' => b'+',
            b'_' => b'/',
            b => b,
        })
        .collect();
    php2rs_compatibility_tools::value::base64::decode(&text)
}
