//! Port of Symfony\Component\KeyManagement\LocalAead.php: the local half
//! of envelope encryption.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management LocalAead.php

use crate::crypto::{aes_256_gcm_open, aes_256_gcm_seal};
use crate::envelope::Envelope;
use crate::envelope_format::EnvelopeFormat;
use crate::exception::{Result, decryption_failed, logic, runtime};

/// `seal($format, $dataKey, $plaintext, $iv, $aad, ...$fields)`: the
/// ciphertext and the tag.
pub(crate) fn seal(
    format: EnvelopeFormat,
    data_key: &[u8],
    plaintext: &[u8],
    iv: &[u8],
    aad: &[u8],
    fields: &[&[u8]],
) -> Result<(Vec<u8>, Vec<u8>)> {
    check_key_length(data_key)?;
    aes_256_gcm_seal(plaintext, data_key, iv, &bind(format, aad, fields))
        .ok_or_else(|| runtime("Local AEAD encryption failed: unknown error"))
}

/// `open($envelope, $dataKey, $aad)`.
pub(crate) fn open(envelope: &Envelope, data_key: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    check_key_length(data_key)?;
    let empty = php2rs_compatibility_tools::value::PhpString::default();
    let fields = match &envelope.reference {
        Some(reference) => [reference, &envelope.salt],
        None => [
            envelope.key_id.as_ref().unwrap_or(&empty),
            envelope.wrapped_dek.as_ref().unwrap_or(&empty),
        ],
    };
    aes_256_gcm_open(
        envelope.ciphertext.as_bytes(),
        data_key,
        envelope.iv.as_bytes(),
        envelope.tag.as_bytes(),
        &bind(
            envelope.format,
            aad,
            &fields.map(php2rs_compatibility_tools::value::PhpString::as_bytes),
        ),
    )
    .ok_or_else(|| decryption_failed(None))
}

/// `bind($format, $aad, ...$fields)`: the header of the envelope, then the
/// caller's AAD. The lengths keep the fields apart.
fn bind(format: EnvelopeFormat, aad: &[u8], fields: &[&[u8]]) -> Vec<u8> {
    let mut header = format.head(fields);
    header.extend_from_slice(aad);
    header
}

/// `checkKeyLength($format, $dataKey)`.
pub(crate) fn check_key_length(data_key: &[u8]) -> Result<()> {
    if EnvelopeFormat::KEY_BYTES != data_key.len() {
        return Err(logic(format!(
            "The data key must be {} bytes long for \"{}\", {} given.",
            EnvelopeFormat::KEY_BYTES,
            EnvelopeFormat::CIPHER,
            data_key.len()
        )));
    }
    Ok(())
}
