//! Port of Symfony\Component\KeyManagement\Ciphertext.php: what a KMS
//! gives back, with the id of the key that decrypts it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Ciphertext.php

use php2rs_compatibility_tools::value::PhpString;

/// `final class Ciphertext implements \Stringable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ciphertext {
    /// The bytes of the backend: opaque, to be passed back unchanged.
    pub blob: PhpString,
    /// The key that is needed to decrypt them.
    pub key_id: PhpString,
}

impl Ciphertext {
    /// `Ciphertext::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Ciphertext";

    /// `new Ciphertext($blob, $keyId)`.
    pub fn new(blob: impl Into<PhpString>, key_id: impl Into<PhpString>) -> Self {
        Self {
            blob: blob.into(),
            key_id: key_id.into(),
        }
    }

    /// `(string) $ciphertext`: the blob.
    pub const fn as_php_string(&self) -> &PhpString {
        &self.blob
    }
}
