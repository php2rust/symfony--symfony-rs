//! `StandardWebhooksSignature`: the Standard Webhooks signature scheme
//! (<https://www.standardwebhooks.com/>), shared by the sender and the
//! receiver.
//!
//! Upstream: symfony/webhook StandardWebhooksSignature.php

use base64::Engine as _;
use base64::alphabet::STANDARD as ALPHABET;
use base64::engine::general_purpose::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use php2rs_compatibility_tools::value::Thrown;
use symfony_clock::SharedClock;

use crate::hash::hash_hmac_binary;

/// `StandardWebhooksSignature::PREFIX`.
pub const PREFIX: &str = "v1,";

/// `base64_decode($string, true)`: the padding may be missing.
const DECODER: GeneralPurpose = GeneralPurpose::new(
    &ALPHABET,
    GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// `StandardWebhooksSignature::sign($id, $timestamp, $body, $secret)`.
///
/// # Errors
///
/// None: SHA-256 is always known.
pub fn sign(id: &[u8], timestamp: &[u8], body: &[u8], secret: &str) -> Result<Vec<u8>, Thrown> {
    let raw = hash_hmac_binary("sha256", &[id, timestamp, body].join(&b'.'), &key(secret))?;
    Ok(format!("{PREFIX}{}", STANDARD.encode(raw)).into_bytes())
}

/// The specification serializes the secret as base64 behind a `whsec_`
/// prefix.
fn key(secret: &str) -> Vec<u8> {
    let Some(encoded) = secret.strip_prefix("whsec_") else {
        return secret.as_bytes().to_vec();
    };
    // PHP skips white space
    let encoded: String = encoded
        .chars()
        .filter(|c| !matches!(c, ' ' | '\t' | '\n' | '\r'))
        .collect();

    // `?:` takes the secret for '' and for '0'
    match DECODER.decode(encoded) {
        Ok(decoded) if !decoded.is_empty() && decoded != b"0" => decoded,
        _ => secret.as_bytes().to_vec(),
    }
}

/// `$clock?->now()->getTimestamp() ?? time()`.
pub(crate) fn timestamp(clock: Option<&SharedClock>) -> i64 {
    clock.map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
        clock.now().get_timestamp()
    })
}
