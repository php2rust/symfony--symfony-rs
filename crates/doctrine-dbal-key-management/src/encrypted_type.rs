//! Port of EncryptedType.php: a column type that encrypts the values of
//! another type.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-dbal-key-management EncryptedType.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::numeric::var_export_float;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::{ConversionError, ConversionExceptionKind, Type};
use php2rust_doctrine_dbal::{Exception, ParameterType};
use symfony_key_management::exception::{INVALID_ARGUMENT, Result, invalid_argument, is_a};
use symfony_key_management::{Envelope, EnvelopeCrypter};

use crate::binary_column::bytes;

/// Tells this context from anything else that is authenticated under the
/// same key.
const CONTEXT_LABEL: &[u8] = b"symfony/key-management/doctrine-dbal/encrypted-type/v1";

/// `class EncryptedType`: encrypts what the parent type writes, and gives
/// the parent type what it decrypts.
///
/// The key and the name of the parent type are authenticated with each
/// value, so a value of another column type or key cannot be read. The row
/// is not: a type never sees it. The key is the name of a master key for an
/// [`EnvelopeEncrypter`], and a scope for a [`StoredEnvelopeEncrypter`].
///
/// The column has no length limit, whatever length the mapping declares:
/// that length is the one of the plaintext, and the ciphertext is longer.
///
/// Register one instance for each pair of parent type and key in the type
/// provider of the connection's configuration.
///
/// [`EnvelopeEncrypter`]: symfony_key_management::EnvelopeEncrypter
/// [`StoredEnvelopeEncrypter`]: symfony_key_management::StoredEnvelopeEncrypter
#[derive(Debug, Clone)]
pub struct EncryptedType {
    parent_type: Arc<dyn Type>,
    envelopes: Arc<dyn EnvelopeCrypter>,
    key: PhpString,
    context: Vec<u8>,
}

/// `pack('n', \strlen($text)).$text`; `None` when the length has no place
/// in two bytes.
fn with_length(text: &[u8]) -> Option<Vec<u8>> {
    let length = u16::try_from(text.len()).ok()?;
    Some([&length.to_be_bytes()[..], text].concat())
}

impl EncryptedType {
    /// `EncryptedType::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineDbal\\EncryptedType";

    /// `new EncryptedType($parentType, $envelopes, $key, $typeName)`.
    ///
    /// Without a `type_name`, the class of the parent type is the name. A
    /// name of its own lets the class of the parent type change later.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a key or a type name of more than
    /// 65535 bytes.
    pub fn new(
        parent_type: Arc<dyn Type>,
        envelopes: Arc<dyn EnvelopeCrypter>,
        key: impl Into<PhpString>,
        type_name: Option<&[u8]>,
    ) -> Result<Self> {
        let key = key.into();
        let packed_key = with_length(key.as_bytes()).ok_or_else(|| {
            invalid_argument(format!(
                "The key of an encrypted type is at most 65535 bytes long, {} given.",
                key.len()
            ))
        })?;
        let type_name = type_name.unwrap_or_else(|| parent_type.class().as_bytes());
        let packed_name = with_length(type_name).ok_or_else(|| {
            invalid_argument(format!(
                "The parent type name of an encrypted type is at most 65535 bytes long, {} given.",
                type_name.len()
            ))
        })?;
        let context = [CONTEXT_LABEL, &packed_key, &packed_name].concat();

        Ok(Self {
            parent_type,
            envelopes,
            key,
            context,
        })
    }
}

impl Type for EncryptedType {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn convert_to_database_value(
        &self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        let plaintext = match self
            .parent_type
            .convert_to_database_value(value, platform)?
        {
            Value::Null => return Ok(Value::Null),
            Value::Float(float) if !float.is_finite() => {
                return Err(invalid_argument(
                    "The value to encrypt is a float that is not finite, which cannot be stored as text and read back.",
                )
                .into());
            }
            // the cast to string of PHP rounds a float for a reader
            Value::Float(float) => PhpString::from(var_export_float(float)),
            value => bytes(Self::CLASS, &value)?,
        };
        let envelope =
            self.envelopes
                .encrypt(self.key.as_bytes(), plaintext.as_bytes(), &self.context)?;
        Ok(Value::String(envelope.to_bytes()))
    }

    fn convert_to_php_value(
        &self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        if value.is_null() {
            return self
                .parent_type
                .convert_to_php_value(&Value::Null, platform);
        }

        let stored = bytes(Self::CLASS, value)?;
        let envelope = Envelope::from_bytes(stored.as_bytes()).map_err(|e| {
            if !is_a(&e, INVALID_ARGUMENT) {
                return e;
            }
            let mut thrown = Thrown::new(
                ConversionExceptionKind::ValueNotConvertible.class(),
                "Stored value is not a valid KeyManagement envelope.",
                0,
            );
            thrown.previous = Some(Box::new(e));
            thrown
        })?;
        let plaintext = self.envelopes.decrypt(&envelope, &self.context)?;
        self.parent_type
            .convert_to_php_value(&Value::String(plaintext.into()), platform)
    }

    fn get_binding_type(&self) -> ParameterType {
        ParameterType::Binary
    }

    fn get_sql_declaration(
        &self,
        column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        let mut column = column.clone();
        column.remove(&"length".into());
        platform.get_blob_type_declaration_sql(&column)
    }
}
