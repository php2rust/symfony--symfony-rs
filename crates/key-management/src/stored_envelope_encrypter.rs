//! Port of Symfony\Component\KeyManagement\StoredEnvelopeEncrypter.php:
//! envelope encryption with the data keys of a store.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management StoredEnvelopeEncrypter.php

use std::sync::Arc;

use zeroize::Zeroizing;

use crate::crypto::{hkdf_sha256, random_bytes};
use crate::data_key_store::DataKeyStoreInterface;
use crate::envelope::Envelope;
use crate::envelope_encrypter::{
    EnvelopeCrypter, EnvelopeDecrypterInterface, EnvelopeEncrypterInterface,
};
use crate::envelope_format::EnvelopeFormat;
use crate::exception::{Result, logic};
use crate::local_aead;

const KEY_DERIVATION_CONTEXT: &[u8] = b"symfony/key-management/stored-envelope/v1";

/// `final class StoredEnvelopeEncrypter`: the key of a payload is derived
/// from the scope's data key and a fresh salt, and the envelope has the
/// reference and the salt. The AAD binds the payload only, as the whole
/// scope shares the data key.
#[derive(Debug, Clone)]
pub struct StoredEnvelopeEncrypter {
    store: Arc<dyn DataKeyStoreInterface>,
    self_contained: Option<Arc<dyn EnvelopeDecrypterInterface>>,
}

impl StoredEnvelopeEncrypter {
    /// `StoredEnvelopeEncrypter::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\StoredEnvelopeEncrypter";
    const FORMAT: EnvelopeFormat = EnvelopeFormat::Stored;

    /// `new StoredEnvelopeEncrypter($store, $selfContained)`:
    /// `self_contained` reads the envelopes that have their own data key,
    /// which a progressive migration needs.
    pub fn new(
        store: Arc<dyn DataKeyStoreInterface>,
        self_contained: Option<Arc<dyn EnvelopeDecrypterInterface>>,
    ) -> Self {
        Self {
            store,
            self_contained,
        }
    }
}

/// `deriveKey($rootKey, $salt)`.
fn derive_key(root_key: &[u8], salt: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    local_aead::check_key_length(root_key)?;
    Ok(Zeroizing::new(hkdf_sha256(
        root_key,
        KEY_DERIVATION_CONTEXT,
        salt,
    )))
}

impl EnvelopeEncrypterInterface for StoredEnvelopeEncrypter {
    fn encrypt(&self, key: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Envelope> {
        let format = Self::FORMAT;
        let data_key = self.store.current(key)?;
        let salt = random_bytes(format.salt_bytes())?;
        let iv = random_bytes(EnvelopeFormat::IV_BYTES)?;

        let (ciphertext, tag) = data_key.use_key(|root_key| {
            let payload_key = derive_key(root_key, &salt)?;
            local_aead::seal(
                format,
                payload_key.as_slice(),
                plaintext,
                &iv,
                aad,
                &[data_key.reference.as_bytes(), &salt],
            )
        })?;

        Envelope::referencing(data_key.reference.clone(), iv, tag, ciphertext, salt)
    }
}

impl EnvelopeDecrypterInterface for StoredEnvelopeEncrypter {
    fn decrypt(&self, envelope: &Envelope, aad: &[u8]) -> Result<Vec<u8>> {
        if let Some(reference) = &envelope.reference {
            return self.store.get(reference.as_bytes())?.use_key(|root_key| {
                let payload_key = derive_key(root_key, envelope.salt.as_bytes())?;
                local_aead::open(envelope, payload_key.as_slice(), aad)
            });
        }

        match &self.self_contained {
            Some(decrypter) => decrypter.decrypt(envelope, aad),
            None => Err(logic(format!(
                "The envelope carries its own data key; give \"{}\" a decrypter for that format to read it, which is what the \"key_management.store.read_self_contained\" option does.",
                Self::CLASS
            ))),
        }
    }
}

impl EnvelopeCrypter for StoredEnvelopeEncrypter {
    fn class(&self) -> &str {
        Self::CLASS
    }
}
