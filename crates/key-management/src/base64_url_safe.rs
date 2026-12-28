//! Port of Symfony\Component\KeyManagement\Base64UrlSafe.php: URL-safe
//! base64, RFC 4648 section 5.
//!
//! Encoding is strictly URL-safe and has no padding. Decoding also takes
//! the standard alphabet and padding, so what `base64_encode()` gives
//! decodes too, and it skips whitespace as `base64_decode()` does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Base64UrlSafe.php

/// `Base64UrlSafe::encode($bytes)`.
pub fn encode(bytes: &[u8]) -> String {
    php2rs_compatibility_tools::value::base64::encode(bytes)
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_")
}

/// `Base64UrlSafe::decode($value)`: `None` where PHP gives `false`.
pub fn decode(value: &[u8]) -> Option<Vec<u8>> {
    let standard: Vec<u8> = value
        .iter()
        .map(|byte| match byte {
            b'-' => b'+',
            b'_' => b'/',
            other => *other,
        })
        .collect();
    php2rs_compatibility_tools::value::base64::decode_strict(&standard)
}
