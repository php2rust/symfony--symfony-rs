//! Port of Symfony\Component\KeyManagement\EnvelopeFormat.php,
//! SelfContainedFormat.php and StoredFormat.php: how an envelope is laid
//! out, and with which AEAD parameters.
//!
//! PHP has an abstract class with the two shipped formats as subclasses,
//! and says that an application cannot add one: here they are the cases of
//! an enum. The leading byte of a frame is the id of its format; ids and
//! layouts are frozen.
//!
//! - self-contained: `[1][2-byte keyId length][keyId][2-byte wrappedDek
//!   length][wrappedDek][iv][tag][ciphertext]`;
//! - stored: `[2][2-byte reference length][reference][32-byte
//!   salt][12-byte IV][16-byte tag][ciphertext]`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management EnvelopeFormat.php SelfContainedFormat.php StoredFormat.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString};

use crate::envelope::Envelope;
use crate::exception::{Result, invalid_argument, logic};

/// `abstract class EnvelopeFormat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeFormat {
    /// `SelfContainedFormat`: the frame has its own wrapped data key.
    SelfContained,
    /// `StoredFormat`: the frame refers to a data key of a store. The key
    /// of a payload is derived from it with the salt of the frame.
    Stored,
}

fn invalid_frame() -> php2rs_compatibility_tools::value::Thrown {
    invalid_argument("Invalid envelope frame.")
}

impl EnvelopeFormat {
    /// `SelfContainedFormat::ID`.
    pub const SELF_CONTAINED_ID: u8 = 1;
    /// `StoredFormat::ID`.
    pub const STORED_ID: u8 = 2;

    /// `EnvelopeFormat::fromId($id)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when no shipped format has the id.
    pub fn from_id(id: i64) -> Result<Self> {
        match u8::try_from(id) {
            Ok(Self::SELF_CONTAINED_ID) => Ok(Self::SelfContained),
            Ok(Self::STORED_ID) => Ok(Self::Stored),
            _ => Err(invalid_argument(format!(
                "Unsupported envelope format (id 0x{id:02x})."
            ))),
        }
    }

    /// `$format instanceof StoredFormat`.
    pub fn is_stored(self) -> bool {
        self == Self::Stored
    }

    /// `id()`: the leading byte of every frame.
    pub const fn id(self) -> u8 {
        match self {
            Self::SelfContained => Self::SELF_CONTAINED_ID,
            Self::Stored => Self::STORED_ID,
        }
    }

    /// `keyBytes()`.
    pub const KEY_BYTES: usize = 32;

    /// `ivBytes()`.
    pub const IV_BYTES: usize = 12;

    /// `tagBytes()`.
    pub const TAG_BYTES: usize = 16;

    /// `StoredFormat::saltBytes()`; a self-contained frame has no salt.
    pub const fn salt_bytes(self) -> usize {
        match self {
            Self::SelfContained => 0,
            Self::Stored => 32,
        }
    }

    /// `cipher()`: the name that `openssl_encrypt()` takes.
    pub const CIPHER: &'static str = "aes-256-gcm";

    /// `$format::class`.
    const fn class_name(self) -> &'static str {
        match self {
            Self::SelfContained => "Symfony\\Component\\KeyManagement\\SelfContainedFormat",
            Self::Stored => "Symfony\\Component\\KeyManagement\\StoredFormat",
        }
    }

    /// `frame($envelope)`.
    ///
    /// # Errors
    ///
    /// `LogicException` when the envelope has the other shape.
    pub fn frame(self, envelope: &Envelope) -> Result<PhpString> {
        let mut frame = match self {
            Self::SelfContained => {
                let (Some(key_id), Some(wrapped_dek)) = (&envelope.key_id, &envelope.wrapped_dek)
                else {
                    return Err(logic(format!(
                        "An envelope framed as \"{}\" must carry its wrapped data key.",
                        self.class_name()
                    )));
                };
                self.head(&[key_id.as_bytes(), wrapped_dek.as_bytes()])
            }
            Self::Stored => {
                let Some(reference) = &envelope.reference else {
                    return Err(logic(format!(
                        "An envelope framed as \"{}\" must carry a data key reference.",
                        self.class_name()
                    )));
                };
                let mut head = self.head(&[reference.as_bytes()]);
                head.extend_from_slice(envelope.salt.as_bytes());
                head
            }
        };
        for part in [&envelope.iv, &envelope.tag, &envelope.ciphertext] {
            frame.extend_from_slice(part.as_bytes());
        }
        Ok(PhpString::from(frame))
    }

    /// `parse($bytes)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a malformed frame, or one of another
    /// format.
    pub fn parse(self, bytes: &[u8]) -> Result<Envelope> {
        let Some((id, rest)) = bytes.split_first() else {
            return Err(invalid_argument("Invalid envelope format."));
        };
        if *id != self.id() {
            return Err(invalid_argument("Invalid envelope format."));
        }

        match self {
            Self::SelfContained => {
                let (key_id, rest) = read_field(rest)?;
                let (wrapped_dek, rest) = read_field(rest)?;
                let (iv, tag, ciphertext) = Self::read_tail(rest)?;
                Envelope::self_contained(key_id, wrapped_dek, iv, tag, ciphertext)
            }
            Self::Stored => {
                let (reference, rest) = read_field(rest)?;
                let (salt, rest) = rest
                    .split_at_checked(self.salt_bytes())
                    .ok_or_else(invalid_frame)?;
                let (iv, tag, ciphertext) = Self::read_tail(rest)?;
                Envelope::referencing(reference, iv, tag, ciphertext, salt)
            }
        }
    }

    /// `head(...$fields)`: the id, then each field after its length on two
    /// bytes. It also starts the bytes that the local AEAD authenticates.
    pub(crate) fn head(self, fields: &[&[u8]]) -> Vec<u8> {
        let mut head = vec![self.id()];
        for field in fields {
            // `pack('n')` keeps the lower 16 bits.
            #[expect(clippy::cast_possible_truncation, reason = "pack('n', strlen($field))")]
            head.extend_from_slice(&(field.len() as u16).to_be_bytes());
            head.extend_from_slice(field);
        }
        head
    }

    /// `readTail($bytes, $offset, $length)`: the nonce, the tag and the
    /// ciphertext that end every frame.
    fn read_tail(bytes: &[u8]) -> Result<(&[u8], &[u8], &[u8])> {
        let (iv, rest) = bytes
            .split_at_checked(Self::IV_BYTES)
            .ok_or_else(invalid_frame)?;
        let (tag, ciphertext) = rest
            .split_at_checked(Self::TAG_BYTES)
            .ok_or_else(invalid_frame)?;
        Ok((iv, tag, ciphertext))
    }
}

/// `readField($bytes, &$offset, $length)`: the field and what follows it.
fn read_field(bytes: &[u8]) -> Result<(&[u8], &[u8])> {
    let (length, rest) = bytes.split_first_chunk().ok_or_else(invalid_frame)?;
    rest.split_at_checked(usize::from(u16::from_be_bytes(*length)))
        .ok_or_else(invalid_frame)
}

impl PhpObject for EnvelopeFormat {
    fn class(&self) -> &str {
        self.class_name()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Component\\KeyManagement\\EnvelopeFormat"
    }
}
