//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Kmip\RequestClientInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Kmip/RequestClientInterface.php

use std::collections::BTreeMap;
use std::fmt;

use symfony_key_management::exception::Result;

use crate::kmip::ttlv::Item;

/// The operation Encrypt.
pub const ENCRYPT: i64 = 0x1f;
/// The operation Decrypt.
pub const DECRYPT: i64 = 0x20;
/// Block Cipher Mode, in the Cryptographic Parameters.
pub const BLOCK_CIPHER_MODE: u32 = 0x42_0011;
/// Cryptographic Algorithm, in the Cryptographic Parameters.
pub const CRYPTOGRAPHIC_ALGORITHM: u32 = 0x42_0028;
/// The structure with the cryptographic settings of an operation.
pub const CRYPTOGRAPHIC_PARAMETERS: u32 = 0x42_002b;
/// The identifier of the server's key.
pub const UNIQUE_IDENTIFIER: u32 = 0x42_0094;
/// The input or the output of Encrypt and Decrypt.
pub const DATA: u32 = 0x42_00c2;
/// IV/Counter/Nonce: the initialization vector.
pub const IV: u32 = 0x42_003d;
/// IV Length in bits, in the Cryptographic Parameters.
pub const IV_LENGTH: u32 = 0x42_00cd;
/// Tag Length in bytes, in the Cryptographic Parameters.
pub const TAG_LENGTH: u32 = 0x42_00ce;
/// Authenticated Encryption Additional Data.
pub const AAD: u32 = 0x42_00fe;
/// Authenticated Encryption Tag.
pub const TAG: u32 = 0x42_00ff;

/// The items of a payload, by their tag.
pub type Fields = BTreeMap<u32, Item>;

/// Sends one KMIP operation, whose payload is encoded as TTLV items.
pub trait RequestClientInterface: fmt::Debug + Send + Sync {
    /// `request($operation, $payload)`: the items of the answer's payload.
    ///
    /// # Errors
    ///
    /// [`OperationFailed`](crate::kmip::OperationFailed) for a failure that
    /// the server reports, `RuntimeException` for an answer that is not as
    /// KMIP says.
    fn request(&self, operation: i64, payload: &[u8]) -> Result<Fields>;
}
