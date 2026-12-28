//! Port of Test/InMemoryKms.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_compatibility_tools::value::{PhpString, Thrown};

use crate::ciphertext::Ciphertext;
use crate::crypto::random_bytes;
use crate::data_key::DataKey;
use crate::exception::{Result, decryption_failed};
use crate::kms::{
    DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface, EncrypterInterface, KmsInterface,
};

/// `final class InMemoryKms`: a KMS client without cryptography, for tests
/// only.
///
/// A ciphertext is the plaintext after a marker with the name of the
/// client, the key id and the AAD
/// (`encrypted/<name>/<keyId>/<hex(aad)>/<plaintext>`). So a test cannot
/// take a plaintext for a ciphertext, and another key id, another AAD or
/// another client fails to decrypt.
#[derive(Debug)]
pub struct InMemoryKms {
    /// What tells the ciphertexts of this client from those of another.
    pub name: PhpString,
    calls: AtomicU64,
}

impl InMemoryKms {
    /// `InMemoryKms::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Test\\InMemoryKms";
    /// `InMemoryKms::CIPHERTEXT_PREFIX`.
    pub const CIPHERTEXT_PREFIX: &'static str = "encrypted/";

    /// `new InMemoryKms()`: with a random name.
    ///
    /// # Errors
    ///
    /// When the system gives no random bytes.
    pub fn new() -> Result<Self> {
        Ok(Self::named(PhpString::from(bin2hex(&random_bytes(8)?))))
    }

    /// `new InMemoryKms($name)`.
    pub fn named(name: impl Into<PhpString>) -> Self {
        Self {
            name: name.into(),
            calls: AtomicU64::new(0),
        }
    }

    /// `$kms->calls`: the calls made to this client; a data key counts for
    /// two, as it is encrypted.
    pub fn calls(&self) -> u64 {
        self.calls.load(Ordering::Relaxed)
    }

    fn count(&self) {
        self.calls.fetch_add(1, Ordering::Relaxed);
    }

    fn marker(&self, key_id: &[u8], aad: &[u8]) -> Vec<u8> {
        [
            Self::CIPHERTEXT_PREFIX.as_bytes(),
            self.name.as_bytes(),
            b"/",
            key_id,
            b"/",
            &bin2hex(aad),
            b"/",
        ]
        .concat()
    }
}

impl EncrypterInterface for InMemoryKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.count();
        let mut blob = self.marker(key_id, aad);
        blob.extend_from_slice(plaintext);
        Ok(Ciphertext::new(blob, key_id))
    }
}

impl DecrypterInterface for InMemoryKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        self.count();
        ciphertext
            .blob
            .as_bytes()
            .strip_prefix(&self.marker(ciphertext.key_id.as_bytes(), aad)[..])
            .map(<[u8]>::to_vec)
            .ok_or_else(|| decryption_failed(None))
    }
}

impl DataKeyGeneratorInterface for InMemoryKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        self.count();
        let length = usize::try_from(length)
            .ok()
            .filter(|length| *length > 0)
            .ok_or_else(|| {
                Thrown::new(
                    "ValueError",
                    "random_bytes(): Argument #1 ($length) must be greater than 0",
                    0,
                )
            })?;
        let plaintext = random_bytes(length)?;
        let wrapped = self.encrypt(key_id, &plaintext, aad)?;
        Ok(DataKey::new(plaintext, wrapped))
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.encrypt(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        Ok(DataKey::new(self.decrypt(wrapped, aad)?, wrapped.clone()))
    }
}

impl KmsInterface for InMemoryKms {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}
