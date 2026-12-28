//! Port of Symfony\Component\KeyManagement\Envelope.php: an encrypted
//! payload with what is needed to get its data key.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Envelope.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};

use crate::envelope_format::EnvelopeFormat;
use crate::exception::{Result, invalid_argument};

/// What the 2-byte length field of a frame can say.
const MAX_FIELD_BYTES: usize = 0xffff;

/// `final class Envelope implements \Stringable`. An envelope has its
/// wrapped data key ([`Envelope::self_contained`]), or it refers to a
/// stored one ([`Envelope::referencing`]); its format says which.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Envelope {
    pub format: EnvelopeFormat,
    pub iv: PhpString,
    pub tag: PhpString,
    pub ciphertext: PhpString,
    pub key_id: Option<PhpString>,
    pub wrapped_dek: Option<PhpString>,
    pub reference: Option<PhpString>,
    pub salt: PhpString,
}

/// `assertFits($name, $value)`.
fn assert_fits(name: &str, value: &[u8]) -> Result<()> {
    if value.len() > MAX_FIELD_BYTES {
        return Err(invalid_argument(format!(
            "Envelope \"{name}\" is too long: max {MAX_FIELD_BYTES} bytes, {} given.",
            value.len()
        )));
    }
    Ok(())
}

/// `assertLength($name, $value, $expectedBytes)`: these fields have no
/// length in the frame, so another length would be read shifted.
fn assert_length(name: &str, value: &[u8], expected_bytes: usize) -> Result<()> {
    if value.len() != expected_bytes {
        return Err(invalid_argument(format!(
            "Envelope \"{name}\" must be {expected_bytes} bytes long, {} given.",
            value.len()
        )));
    }
    Ok(())
}

impl Envelope {
    /// `Envelope::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Envelope";

    /// `Envelope::selfContained($keyId, $wrappedDek, $iv, $tag,
    /// $ciphertext)`: an envelope that carries its own wrapped data key.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a field that the frame cannot hold.
    pub fn self_contained(
        key_id: impl Into<PhpString>,
        wrapped_dek: impl Into<PhpString>,
        iv: impl Into<PhpString>,
        tag: impl Into<PhpString>,
        ciphertext: impl Into<PhpString>,
    ) -> Result<Self> {
        let (key_id, wrapped_dek, iv, tag) =
            (key_id.into(), wrapped_dek.into(), iv.into(), tag.into());
        assert_fits("key id", key_id.as_bytes())?;
        assert_fits("wrapped data key", wrapped_dek.as_bytes())?;
        let format = EnvelopeFormat::SelfContained;
        assert_length("iv", iv.as_bytes(), EnvelopeFormat::IV_BYTES)?;
        assert_length("tag", tag.as_bytes(), EnvelopeFormat::TAG_BYTES)?;

        Ok(Self {
            format,
            iv,
            tag,
            ciphertext: ciphertext.into(),
            key_id: Some(key_id),
            wrapped_dek: Some(wrapped_dek),
            reference: None,
            salt: PhpString::default(),
        })
    }

    /// `Envelope::referencing($reference, $iv, $tag, $ciphertext, $salt)`:
    /// an envelope that refers to a data key of a store.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a field that the frame cannot hold.
    pub fn referencing(
        reference: impl Into<PhpString>,
        iv: impl Into<PhpString>,
        tag: impl Into<PhpString>,
        ciphertext: impl Into<PhpString>,
        salt: impl Into<PhpString>,
    ) -> Result<Self> {
        let (reference, iv, tag, salt) = (reference.into(), iv.into(), tag.into(), salt.into());
        assert_fits("data key reference", reference.as_bytes())?;
        let format = EnvelopeFormat::Stored;
        assert_length("iv", iv.as_bytes(), EnvelopeFormat::IV_BYTES)?;
        assert_length("tag", tag.as_bytes(), EnvelopeFormat::TAG_BYTES)?;
        assert_length("salt", salt.as_bytes(), format.salt_bytes())?;

        Ok(Self {
            format,
            iv,
            tag,
            ciphertext: ciphertext.into(),
            key_id: None,
            wrapped_dek: None,
            reference: Some(reference),
            salt,
        })
    }

    /// `(string) $envelope`: the frame of its format.
    pub fn to_bytes(&self) -> PhpString {
        // An envelope has the fields that its format frames.
        self.format.frame(self).unwrap_or_default()
    }

    /// `Envelope::fromBytes($bytes)`: the format is the leading byte.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a malformed frame or an unknown
    /// format.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let Some(id) = bytes.first() else {
            return Err(invalid_argument("Invalid envelope frame."));
        };
        EnvelopeFormat::from_id(i64::from(*id))?.parse(bytes)
    }
}

impl PhpObject for Envelope {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let string = |value: &PhpString| Value::String(value.clone());
        let optional = |value: &Option<PhpString>| value.as_ref().map_or(Value::Null, string);
        PhpArray::from_iter([
            (Key::from("format"), Value::new_object(self.format)),
            (Key::from("iv"), string(&self.iv)),
            (Key::from("tag"), string(&self.tag)),
            (Key::from("ciphertext"), string(&self.ciphertext)),
            (Key::from("keyId"), optional(&self.key_id)),
            (Key::from("wrappedDek"), optional(&self.wrapped_dek)),
            (Key::from("reference"), optional(&self.reference)),
            (Key::from("salt"), string(&self.salt)),
        ])
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.to_bytes())
    }
}
