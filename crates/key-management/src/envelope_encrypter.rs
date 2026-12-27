//! Port of Symfony\Component\KeyManagement\EnvelopeEncrypterInterface.php,
//! EnvelopeDecrypterInterface.php and EnvelopeEncrypter.php: a payload of
//! any size, encrypted locally with a data key of the KMS.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management EnvelopeEncrypterInterface.php EnvelopeDecrypterInterface.php EnvelopeEncrypter.php

use std::fmt;
use std::sync::Arc;

use crate::ciphertext::Ciphertext;
use crate::crypto::random_bytes;
use crate::envelope::Envelope;
use crate::envelope_format::EnvelopeFormat;
use crate::exception::{Result, logic};
use crate::kms::DataKeyGeneratorInterface;
use crate::local_aead;

/// `interface EnvelopeEncrypterInterface`.
pub trait EnvelopeEncrypterInterface: fmt::Debug + Send + Sync {
    /// `encrypt($key, $plaintext, $aad)`: `key` selects the data key, which
    /// is the master key for [`EnvelopeEncrypter`] and the scope for
    /// [`StoredEnvelopeEncrypter`](crate::stored_envelope_encrypter::StoredEnvelopeEncrypter).
    ///
    /// # Errors
    ///
    /// `KeyNotFoundException` for a key that the KMS does not know,
    /// `RuntimeException` for any other failure of the backend.
    fn encrypt(&self, key: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Envelope>;
}

/// `interface EnvelopeDecrypterInterface`.
pub trait EnvelopeDecrypterInterface: fmt::Debug + Send + Sync {
    /// `decrypt($envelope, $aad)`.
    ///
    /// # Errors
    ///
    /// `DecryptionFailedException` for an invalid envelope, an unknown key
    /// or another AAD, `DataKeyNotFoundException` for a reference that the
    /// store does not hold, `LogicException` for a format that this
    /// decrypter cannot read.
    fn decrypt(&self, envelope: &Envelope, aad: &[u8]) -> Result<Vec<u8>>;
}

/// `EnvelopeEncrypterInterface&EnvelopeDecrypterInterface`.
pub trait EnvelopeCrypter: EnvelopeEncrypterInterface + EnvelopeDecrypterInterface {
    /// `$encrypter::class`.
    fn class(&self) -> &str;
}

/// `final class EnvelopeEncrypter`: asks the KMS for a fresh data key for
/// each payload, and puts its wrapped form in the envelope.
///
/// The AAD binds the payload locally and is not given to the KMS, so it
/// works with backends that take none.
#[derive(Debug, Clone)]
pub struct EnvelopeEncrypter {
    kms: Arc<dyn DataKeyGeneratorInterface>,
}

impl EnvelopeEncrypter {
    /// `EnvelopeEncrypter::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\EnvelopeEncrypter";
    const FORMAT: EnvelopeFormat = EnvelopeFormat::SelfContained;

    /// `new EnvelopeEncrypter($kms)`.
    pub fn new(kms: Arc<dyn DataKeyGeneratorInterface>) -> Self {
        Self { kms }
    }
}

impl EnvelopeEncrypterInterface for EnvelopeEncrypter {
    fn encrypt(&self, key: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Envelope> {
        let format = Self::FORMAT;
        let length = i64::try_from(EnvelopeFormat::KEY_BYTES).unwrap_or(i64::MAX);
        let data_key = self.kms.generate_data_key(key, length, b"")?;
        let iv = random_bytes(EnvelopeFormat::IV_BYTES)?;
        let wrapped = &data_key.wrapped;

        let (ciphertext, tag) = data_key.use_key(|dek| {
            local_aead::seal(
                format,
                dek,
                plaintext,
                &iv,
                aad,
                &[wrapped.key_id.as_bytes(), wrapped.blob.as_bytes()],
            )
        })?;

        Envelope::self_contained(
            wrapped.key_id.clone(),
            wrapped.blob.clone(),
            iv,
            tag,
            ciphertext,
        )
    }
}

impl EnvelopeDecrypterInterface for EnvelopeEncrypter {
    fn decrypt(&self, envelope: &Envelope, aad: &[u8]) -> Result<Vec<u8>> {
        let (EnvelopeFormat::SelfContained, Some(wrapped_dek), Some(key_id)) =
            (envelope.format, &envelope.wrapped_dek, &envelope.key_id)
        else {
            return Err(logic(format!(
                "The envelope refers to a stored data key, which \"{}\" cannot resolve.",
                Self::CLASS
            )));
        };

        let wrapped = Ciphertext::new(wrapped_dek.clone(), key_id.clone());
        self.kms
            .unwrap_data_key(&wrapped, b"")?
            .use_key(|dek| local_aead::open(envelope, dek, aad))
    }
}

impl EnvelopeCrypter for EnvelopeEncrypter {
    fn class(&self) -> &str {
        Self::CLASS
    }
}
