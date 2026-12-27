//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Kmip\Aead.php.
//!
//! KMIP has separate fields for the encrypted data, the IV and the
//! authentication tag; the bridge stores them in one blob. It begins with a
//! header: a byte for the format (0x01), the Cryptographic Algorithm and the
//! Block Cipher Mode of KMIP in four bytes each, and a byte for the length
//! of the IV. The IV, the tag of 16 bytes and the encrypted data follow.
//!
//! The header is the start of the authenticated additional data, so a
//! changed header makes the decryption fail. The algorithm and the mode are
//! stored so that another cipher can be selected later; the length of the
//! IV keeps old ciphertexts readable after a change of the configuration.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Kmip/Aead.php

use symfony_key_management::Ciphertext;
use symfony_key_management::crypto::{hash_equals, random_bytes};
use symfony_key_management::exception::{Result, decryption_failed, invalid_argument, runtime};

use crate::kmip::request_client_interface::{
    AAD, BLOCK_CIPHER_MODE, CRYPTOGRAPHIC_ALGORITHM, CRYPTOGRAPHIC_PARAMETERS, DATA, DECRYPT,
    ENCRYPT, Fields, IV, IV_LENGTH, RequestClientInterface, TAG, TAG_LENGTH, UNIQUE_IDENTIFIER,
};
use crate::kmip::ttlv;

/// The length of the IV that NIST SP 800-38D recommends for GCM.
pub const DEFAULT_IV_LENGTH: i64 = 12;

const FORMAT: u8 = 1;
const HEADER_LENGTH: usize = 10;
const FIXED_IV_LENGTH: u8 = 12;
const MIN_IV_LENGTH: u8 = 12;
const TAG_LENGTH_BYTES: usize = 16;

/// The Cryptographic Algorithm and the Block Cipher Mode of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parameters {
    pub algorithm: u32,
    /// Zeros for an algorithm that has no mode.
    pub mode: [u8; 4],
}

const AES: u32 = 0x03;
const NO_BLOCK_CIPHER_MODE: [u8; 4] = [0; 4];

/// AES in Galois/Counter Mode.
pub const AES_GCM: Parameters = Parameters {
    algorithm: AES,
    mode: [0, 0, 0, 9],
};

/// ChaCha20-Poly1305, which has no mode.
pub const CHACHA20_POLY1305: Parameters = Parameters {
    algorithm: 0x1e,
    mode: NO_BLOCK_CIPHER_MODE,
};

/// `final class Aead`: encrypts and decrypts with authenticated ciphers
/// through the operations Encrypt and Decrypt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aead {
    iv_length: u8,
    parameters: Parameters,
    /// The mode of AES-GCM-SIV: KMIP has no number for it, so each vendor
    /// has its own.
    vendor_mode: Option<[u8; 4]>,
}

/// The bytes of `/^0x8[0-9A-Fa-f]{7}$/D`.
fn vendor_mode(mode: &[u8]) -> Result<[u8; 4]> {
    let is_mode =
        mode.len() == 10 && mode.starts_with(b"0x8") && mode[2..].iter().all(u8::is_ascii_hexdigit);
    std::str::from_utf8(mode)
        .ok()
        .filter(|_| is_mode)
        .and_then(|mode| u32::from_str_radix(&mode[2..], 16).ok())
        .map(u32::to_be_bytes)
        .ok_or_else(|| {
            invalid_argument("The KMIP AES-GCM-SIV mode must be a hexadecimal value between 0x80000000 and 0x8FFFFFFF.")
        })
}

/// `payload($keyId, $data, $iv, $aad, $algorithm, $mode)`: the payload of
/// Encrypt, and of Decrypt without its tag.
///
/// # Errors
///
/// `FrameTooLarge` for a value that does not fit in one frame.
pub fn payload(
    key_id: &[u8],
    data: &[u8],
    iv: &[u8],
    aad: &[u8],
    cipher: Parameters,
) -> Result<Vec<u8>> {
    let mut parameters = if cipher.mode == NO_BLOCK_CIPHER_MODE {
        Vec::new()
    } else {
        ttlv::encode(BLOCK_CIPHER_MODE, ttlv::ENUMERATION, &cipher.mode)?
    };
    parameters.extend(ttlv::integer(
        CRYPTOGRAPHIC_ALGORITHM,
        i64::from(cipher.algorithm),
        ttlv::ENUMERATION,
    )?);
    if cipher == AES_GCM {
        let bits = i64::try_from(iv.len() * 8).unwrap_or(i64::MAX);
        parameters.extend(ttlv::integer(IV_LENGTH, bits, ttlv::INTEGER)?);
        parameters.extend(ttlv::integer(TAG_LENGTH, 16, ttlv::INTEGER)?);
    }

    Ok([
        ttlv::text(UNIQUE_IDENTIFIER, key_id)?,
        ttlv::structure(CRYPTOGRAPHIC_PARAMETERS, &parameters)?,
        ttlv::bytes(DATA, data)?,
        ttlv::bytes(IV, iv)?,
        ttlv::bytes(AAD, aad)?,
    ]
    .concat())
}

/// `required($fields, $tag, $type)`.
fn required(fields: &Fields, tag: u32, kind: u8) -> Result<&[u8]> {
    let field = fields
        .get(&tag)
        .ok_or_else(|| runtime("Missing KMIP response payload field."))?;
    ttlv::require_type(field, tag, kind)
}

fn check_key_id(fields: &Fields, key_id: &[u8]) -> Result<()> {
    if hash_equals(key_id, required(fields, UNIQUE_IDENTIFIER, ttlv::TEXT)?) {
        Ok(())
    } else {
        Err(runtime("KMIP returned a different key identifier."))
    }
}

/// The parts of a stored ciphertext.
struct Blob<'a> {
    header: &'a [u8; HEADER_LENGTH],
    parameters: Parameters,
    iv: &'a [u8],
    tag: &'a [u8],
    encrypted: &'a [u8],
}

impl Aead {
    /// `new Aead($ivLength, $cipher, $mode)`: the cipher of new
    /// ciphertexts, and the vendor's mode that a stored ciphertext may have
    /// too.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a cipher, a mode or a length that is
    /// not supported.
    pub fn new(iv_length: i64, cipher: &[u8], mode: Option<&[u8]>) -> Result<Self> {
        let vendor_mode = mode.map(vendor_mode).transpose()?;
        let parameters = match cipher {
            b"aes-gcm" => AES_GCM,
            b"chacha20-poly1305" => CHACHA20_POLY1305,
            b"aes-gcm-siv" => Parameters {
                algorithm: AES,
                mode: vendor_mode.ok_or_else(|| {
                    invalid_argument("The KMIP AES-GCM-SIV cipher requires a vendor mode.")
                })?,
            },
            _ => {
                return Err(invalid_argument(
                    "Supported KMIP ciphers are \"aes-gcm\", \"chacha20-poly1305\" and \"aes-gcm-siv\".",
                ));
            }
        };
        // The header has one byte for the length
        let length = u8::try_from(iv_length)
            .ok()
            .filter(|&length| length >= MIN_IV_LENGTH);
        let iv_length = if parameters == AES_GCM {
            length.ok_or_else(|| {
                invalid_argument("The KMIP AES-GCM IV length must be between 12 and 255 bytes.")
            })?
        } else {
            length
                .filter(|&length| length == FIXED_IV_LENGTH)
                .ok_or_else(|| {
                    let name = if parameters == CHACHA20_POLY1305 {
                        "ChaCha20-Poly1305"
                    } else {
                        "AES-GCM-SIV"
                    };
                    invalid_argument(format!("The KMIP \"{name}\" IV length must be 12 bytes."))
                })?
        };
        Ok(Self {
            iv_length,
            parameters,
            vendor_mode,
        })
    }

    /// The length of the IV of new ciphertexts.
    pub const fn iv_length(&self) -> u8 {
        self.iv_length
    }

    /// `encrypt($client, $keyId, $plaintext, $aad)`.
    ///
    /// # Errors
    ///
    /// What the client throws, and `RuntimeException` for an answer that
    /// does not belong to the request.
    pub fn encrypt(
        &self,
        client: &dyn RequestClientInterface,
        key_id: &[u8],
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Ciphertext> {
        let mut header = vec![FORMAT];
        header.extend(self.parameters.algorithm.to_be_bytes());
        header.extend(self.parameters.mode);
        header.push(self.iv_length);
        let iv = random_bytes(usize::from(self.iv_length))?;
        let request = payload(
            key_id,
            plaintext,
            &iv,
            &[&header, aad].concat(),
            self.parameters,
        )?;
        let fields = client.request(ENCRYPT, &request)?;

        check_key_id(&fields, key_id)?;
        let encrypted = required(&fields, DATA, ttlv::BYTES)?;
        let tag = required(&fields, TAG, ttlv::BYTES)?;
        if tag.len() != TAG_LENGTH_BYTES || encrypted.len() != plaintext.len() {
            return Err(runtime("KMIP returned invalid authenticated ciphertext."));
        }
        if let Some(field) = fields.get(&IV)
            && !hash_equals(&iv, ttlv::require_type(field, IV, ttlv::BYTES)?)
        {
            return Err(runtime("KMIP returned a different encryption IV."));
        }

        let blob = [&header, &*iv, tag, encrypted].concat();
        Ok(Ciphertext::new(blob, key_id))
    }

    /// The parts of a blob, or `None` for one that this bridge did not
    /// write, or that has a vendor's mode that is not the configured one.
    fn split<'a>(&self, blob: &'a [u8]) -> Option<Blob<'a>> {
        let (header, rest) = blob.split_first_chunk::<HEADER_LENGTH>()?;
        let &[format, ref cipher @ .., iv_length] = header;
        let (algorithm, mode) = cipher.split_at(4);
        let parameters = Parameters {
            algorithm: u32::from_be_bytes(algorithm.try_into().ok()?),
            mode: mode.try_into().ok()?,
        };
        let has_valid_iv = if parameters == AES_GCM {
            iv_length >= MIN_IV_LENGTH
        } else {
            let is_siv = parameters.algorithm == AES && self.vendor_mode == Some(parameters.mode);
            (is_siv || parameters == CHACHA20_POLY1305) && iv_length == FIXED_IV_LENGTH
        };
        if format != FORMAT || !has_valid_iv {
            return None;
        }
        let (iv, rest) = rest.split_at_checked(usize::from(iv_length))?;
        let (tag, encrypted) = rest.split_at_checked(TAG_LENGTH_BYTES)?;
        Some(Blob {
            header,
            parameters,
            iv,
            tag,
            encrypted,
        })
    }

    /// `decrypt($client, $ciphertext, $aad)`.
    ///
    /// # Errors
    ///
    /// `DecryptionFailedException` for a blob that this bridge did not
    /// write, what the client throws, and `RuntimeException` for an answer
    /// that does not belong to the request.
    pub fn decrypt(
        &self,
        client: &dyn RequestClientInterface,
        ciphertext: &Ciphertext,
        aad: &[u8],
    ) -> Result<Vec<u8>> {
        let blob = self
            .split(ciphertext.blob.as_bytes())
            .ok_or_else(|| decryption_failed(None))?;
        let key_id = ciphertext.key_id.as_bytes();
        let mut request = payload(
            key_id,
            blob.encrypted,
            blob.iv,
            &[blob.header, aad].concat(),
            blob.parameters,
        )?;
        request.extend(ttlv::bytes(TAG, blob.tag)?);
        let fields = client.request(DECRYPT, &request)?;

        check_key_id(&fields, key_id)?;
        let plaintext = required(&fields, DATA, ttlv::BYTES)?;
        if plaintext.len() != blob.encrypted.len() {
            return Err(runtime("KMIP returned invalid plaintext length."));
        }
        Ok(plaintext.to_vec())
    }
}
