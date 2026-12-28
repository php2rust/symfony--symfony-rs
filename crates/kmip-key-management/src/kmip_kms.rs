//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\KmipKms.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management KmipKms.php

use std::str;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown};
use symfony_key_management::crypto::random_bytes;
use symfony_key_management::exception::{
    FRAME_TOO_LARGE, Result, decryption_failed, invalid_argument, key_not_found,
};
use symfony_key_management::key_material::not_serializable;
use symfony_key_management::kms::DataKeyKms;
use symfony_key_management::{
    Ciphertext, DataKey, DataKeyGeneratorInterface, DecrypterInterface, EncrypterInterface,
    KmsInterface,
};

use crate::kmip::ttlv::MAX_FRAME;
use crate::kmip::{Aead, OperationFailed, ProtocolClient, RequestClientInterface};

const MIN_DATA_KEY_LENGTH: usize = 16;
/// The room for the other fields of a frame.
const FRAME_SIZE_RESERVE: usize = 1024;
/// How many characters of a key identifier a message shows.
const MAX_DISPLAY_KEY_ID_LENGTH: usize = 128;
const REASON_ITEM_NOT_FOUND: i64 = 0x01;
const REASON_CRYPTOGRAPHIC_FAILURE: i64 = 0x0a;
const REASON_OBJECT_DESTROYED: i64 = 0x36;
const REASON_OBJECT_NOT_FOUND: i64 = 0x37;

/// `CONTROL_OR_FORMAT_CHARACTER_PATTERN`.
static CONTROL_OR_FORMAT_CHARACTER: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(b"/[\\p{Cc}\\p{Cf}]/u").ok());

/// `final class KmipKms implements EncrypterInterface, DecrypterInterface,
/// DataKeyGeneratorInterface`.
///
/// Encrypts and decrypts under a symmetric key of a KMIP server. Each
/// operation opens a connection. The server gets the plaintext, or a data
/// key that is made here; its own key does not leave it.
///
/// A server that reports a general failure for a decryption gives that
/// failure, not a `DecryptionFailedException`. `PyKMIP` reports a wrong
/// authentication tag so too.
#[derive(Debug, Clone)]
pub struct KmipKms {
    request_client: Arc<dyn RequestClientInterface>,
    cipher: Aead,
}

/// `validateKeyId($keyId)`.
fn validate_key_id(key_id: &[u8]) -> Result<()> {
    if key_id.is_empty()
        || key_id.len() > MAX_FRAME - FRAME_SIZE_RESERVE
        || str::from_utf8(key_id).is_err()
    {
        return Err(invalid_argument(
            "The KMIP key identifier must be a nonempty UTF-8 Text String that fits in one frame.",
        ));
    }
    Ok(())
}

fn is_control_or_format(character: &[u8]) -> bool {
    CONTROL_OR_FORMAT_CHARACTER
        .as_ref()
        .is_some_and(|pattern| matches!(pattern.captures_from(character, 0), Ok(Some(_))))
}

/// `safeKeyId($keyId)`: the start of an identifier, for a message. Control
/// and format characters are shown as their bytes.
#[must_use]
pub fn safe_key_id(key_id: &str) -> String {
    let mut safe = String::new();
    for character in key_id.chars().take(MAX_DISPLAY_KEY_ID_LENGTH) {
        let mut buffer = [0; 4];
        let bytes = character.encode_utf8(&mut buffer).as_bytes();
        if is_control_or_format(bytes) {
            safe.push_str("\\x");
            for &byte in bytes {
                for digit in [byte >> 4, byte & 0xf] {
                    let digit = char::from_digit(u32::from(digit), 16).unwrap_or_default();
                    safe.push(digit.to_ascii_uppercase());
                }
            }
        } else {
            safe.push(character);
        }
    }
    safe
}

/// Whether a failure names the operation and has one of the reasons.
fn is_failure(e: &Thrown, reasons: &[i64]) -> bool {
    OperationFailed::of(e)
        .is_some_and(|failure| failure.has_operation && reasons.contains(&failure.reason))
}

impl KmipKms {
    /// `KmipKms::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Bridge\\Kmip\\KmipKms";

    /// `new KmipKms($requestClient, $ivLength, $cipher, $mode)`.
    /// [`KmipKmsFactory`](crate::KmipKmsFactory) makes one from a DSN.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a cipher, a mode or a length that is
    /// not supported.
    pub fn new(
        request_client: Arc<dyn RequestClientInterface>,
        iv_length: i64,
        cipher: &[u8],
        mode: Option<&[u8]>,
    ) -> Result<Self> {
        Ok(Self {
            request_client,
            cipher: Aead::new(iv_length, cipher, mode)?,
        })
    }

    /// The cipher of new ciphertexts.
    pub const fn cipher(&self) -> &Aead {
        &self.cipher
    }
}

impl EncrypterInterface for KmipKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        validate_key_id(key_id)?;
        self.cipher
            .encrypt(&*self.request_client, key_id, plaintext, aad)
            .map_err(|e| {
                if is_failure(&e, &[REASON_ITEM_NOT_FOUND, REASON_OBJECT_NOT_FOUND]) {
                    let safe = safe_key_id(&String::from_utf8_lossy(key_id));
                    key_not_found(safe.as_bytes(), Some(e))
                } else {
                    e
                }
            })
    }
}

impl DecrypterInterface for KmipKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        validate_key_id(ciphertext.key_id.as_bytes()).map_err(|_| decryption_failed(None))?;
        self.cipher
            .decrypt(&*self.request_client, ciphertext, aad)
            .map_err(|e| {
                let is_bad_ciphertext = e.class == FRAME_TOO_LARGE
                    || is_failure(
                        &e,
                        &[
                            REASON_ITEM_NOT_FOUND,
                            REASON_CRYPTOGRAPHIC_FAILURE,
                            REASON_OBJECT_DESTROYED,
                            REASON_OBJECT_NOT_FOUND,
                        ],
                    );
                if is_bad_ciphertext {
                    decryption_failed(None)
                } else {
                    e
                }
            })
    }
}

impl DataKeyGeneratorInterface for KmipKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        let length = usize::try_from(length)
            .ok()
            .filter(|length| {
                (MIN_DATA_KEY_LENGTH..=MAX_FRAME - FRAME_SIZE_RESERVE).contains(length)
            })
            .ok_or_else(|| {
                invalid_argument(
                    "The KMIP data key length must be at least 16 bytes and fit in one frame.",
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

impl KmsInterface for KmipKms {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}

/// The PHP view: it names the client, which holds the secrets, only by its
/// class.
impl PhpObject for KmipKms {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// PHP's `serialize()` reaches the client, which refuses.
    fn serialize_exception(&self) -> Option<Thrown> {
        Some(not_serializable(ProtocolClient::CLASS))
    }

    fn to_php_string(&self) -> Option<PhpString> {
        None
    }
}
