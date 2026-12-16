//! Port of `Symfony\Bridge\Doctrine\Types\AbstractUidType`: a DBAL type
//! that stores a symfony/uid object as a native GUID column, or as 16
//! bytes on platforms without one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Types/AbstractUidType.php

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Thrown, Value, php_array};
use php2rust_doctrine_dbal::Exception;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::{ConversionError, ConversionException};
use symfony_uid::exception::Error as UidError;
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Ulid, Uuid};

/// `AbstractUidType::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\Types\\AbstractUidType";
/// `AbstractUid::class`.
const ABSTRACT_UID: &str = "Symfony\\Component\\Uid\\AbstractUid";

/// What `getUidClass()` returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UidClass {
    /// `Uuid::class`.
    Uuid,
    /// `Ulid::class`.
    Ulid,
}

impl UidClass {
    /// `$this->getUidClass()::fromString($value)`.
    fn parse(self, value: &[u8]) -> Result<Uid, UidError> {
        match self {
            Self::Uuid => Uuid::from_string(value).map(Uid::Uuid),
            Self::Ulid => Ulid::from_string(value).map(Uid::Ulid),
        }
    }
}

/// `$value instanceof AbstractUid`.
fn is_uid(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.instance_of(ABSTRACT_UID))
}

/// A DBAL error as the PHP exception it is.
fn thrown(e: &Exception) -> Thrown {
    Thrown::new(e.class(), e.message().clone(), 0)
}

/// What a uid type is: its name and its uid class.
#[derive(Debug, Clone, Copy)]
pub struct AbstractUidType {
    /// `getName()`.
    pub name: &'static str,
    /// `getUidClass()`.
    pub uid_class: UidClass,
}

impl AbstractUidType {
    /// `getSQLDeclaration($column, $platform)`.
    ///
    /// # Errors
    ///
    /// What the platform throws.
    pub fn get_sql_declaration(
        column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        if Self::has_native_guid_type(platform)? {
            return platform.get_guid_type_declaration_sql(column);
        }

        platform.get_binary_type_declaration_sql(&php_array! {
            "length" => 16,
            "fixed" => true,
        })
    }

    /// `convertToPHPValue($value, $platform)`.
    ///
    /// # Errors
    ///
    /// `InvalidType` for a value that is not a string, `ValueNotConvertible`
    /// for a string that is not a uid.
    pub fn convert_to_php_value(self, value: &Value) -> Result<Value, ConversionError> {
        if value.is_null() || is_uid(value) {
            return Ok(value.clone());
        }

        let Value::String(text) = value else {
            return Err(self.invalid_type(value));
        };

        match self.uid_class.parse(text.as_bytes()) {
            Ok(uid) => Ok(UidValue::value(uid)),
            Err(e) => Err(self.value_not_convertible(value, e)?),
        }
    }

    /// `convertToDatabaseValue($value, $platform)`.
    ///
    /// # Errors
    ///
    /// `InvalidType` for a value that is neither a uid nor a string,
    /// `ValueNotConvertible` for a string that is not a uid, and what the
    /// uid's method throws.
    pub fn convert_to_database_value(
        self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        let native = Self::has_native_guid_type(platform).map_err(|e| thrown(&e))?;
        let to_string = if native { "toRfc4122" } else { "toBinary" };

        if is_uid(value) {
            let Some(object) = value.as_object() else {
                return Ok(Value::Null);
            };
            return match object.call_method(to_string, &[]) {
                Some(result) => Ok(result?),
                None => Err(ConversionError::Thrown(Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::{to_string}()", object.class()),
                    0,
                ))),
            };
        }

        if value.is_null() || matches!(value, Value::String(s) if s.as_bytes().is_empty()) {
            return Ok(Value::Null);
        }

        let Value::String(text) = value else {
            return Err(self.invalid_type(value));
        };

        match self.uid_class.parse(text.as_bytes()) {
            Ok(uid) => {
                let uid = uid.as_abstract();
                Ok(if native {
                    Value::from(uid.to_rfc4122())
                } else {
                    Value::String(PhpString::from(uid.to_binary()))
                })
            }
            Err(e) => Err(self.value_not_convertible(value, e)?),
        }
    }

    /// `requiresSQLCommentHint($platform)`.
    #[must_use]
    pub const fn requires_sql_comment_hint() -> bool {
        true
    }

    /// `hasNativeGuidType($platform)`.
    fn has_native_guid_type(platform: &dyn AbstractPlatform) -> Result<bool, Exception> {
        Ok(platform.get_guid_type_declaration_sql(&PhpArray::new())?
            != platform.get_string_type_declaration_sql(&php_array! {
                "fixed" => true,
                "length" => 36,
            })?)
    }

    /// `throwInvalidType($value)`.
    fn invalid_type(self, value: &Value) -> ConversionError {
        ConversionException::invalid_type(value, self.name, &["null", "string", ABSTRACT_UID], None)
            .into()
    }

    /// `throwValueNotConvertible($value, $previous)`.
    fn value_not_convertible(
        self,
        value: &Value,
        previous: UidError,
    ) -> Result<ConversionError, Thrown> {
        ConversionException::value_not_convertible(value, self.name, None, Some(Arc::new(previous)))
            .map(ConversionError::from)
    }
}
