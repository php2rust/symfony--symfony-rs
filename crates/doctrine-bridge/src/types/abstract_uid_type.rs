//! Port of Symfony\Bridge\Doctrine\Types\AbstractUidType: a uid column,
//! native where the platform has a GUID type (its RFC 4122 text), else
//! `BINARY(16)` (its bytes).
//!
//! A uid is a PHP object of `Symfony\Component\Uid\AbstractUid`: a
//! [`UidValue`], or another object of that class (a test's mock), whose
//! `toRfc4122()` or `toBinary()` the type calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Types/AbstractUidType.php

use std::collections::HashSet;
use std::sync::{Arc, OnceLock, PoisonError, RwLock};

use php_value::{PhpArray, PhpString, Thrown, Value, php_array};
use php2rust_doctrine_dbal::exception::Exception;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::{ConversionError, ConversionException, Type};
use symfony_uid::uuid::Static;
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Error as UidError, Ulid, Uuid};

/// `AbstractUid::class`.
pub const ABSTRACT_UID: &str = "Symfony\\Component\\Uid\\AbstractUid";

/// The uid class of a type: `getUidClass()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UidClass {
    /// `Uuid::class`.
    Uuid,
    /// `Ulid::class`.
    Ulid,
    /// A subclass of `Uuid` (a test's `CustomUuidId`), by its class name.
    UuidSubclass(&'static str),
}

impl UidClass {
    /// `$this->getUidClass()::fromString($value)`.
    fn parse(self, value: &[u8]) -> Result<Uid, UidError> {
        Ok(match self {
            Self::Uuid => Uid::Uuid(Uuid::from_string(value)?),
            Self::Ulid => Uid::Ulid(Ulid::from_string(value)?),
            Self::UuidSubclass(class) => {
                Uid::Uuid(Uuid::from_string_as(Static::Subclass(class), value)?)
            }
        })
    }
}

/// `AbstractUidType`: the conversions of a uid type, by its name
/// (`getName()`) and uid class (`getUidClass()`).
#[derive(Debug, Clone, Copy)]
pub struct AbstractUidType {
    name: &'static str,
    uid_class: UidClass,
}

impl AbstractUidType {
    /// A uid type named `name` over `uid_class`.
    #[must_use]
    pub const fn new(name: &'static str, uid_class: UidClass) -> Self {
        Self { name, uid_class }
    }

    /// `getName()`.
    #[must_use]
    pub const fn get_name(&self) -> &'static str {
        self.name
    }

    /// `getSQLDeclaration($column, $platform)`.
    ///
    /// # Errors
    ///
    /// What the platform's declaration throws.
    #[expect(clippy::unused_self, reason = "a PHP instance method")]
    pub fn get_sql_declaration(
        &self,
        column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        if has_native_guid_type(platform)? {
            return platform.get_guid_type_declaration_sql(column);
        }
        platform.get_binary_type_declaration_sql(&php_array!["length" => 16_i64, "fixed" => true])
    }

    /// `convertToPHPValue($value, $platform)`.
    ///
    /// # Errors
    ///
    /// `InvalidType` for a value that is not a string, `ValueNotConvertible`
    /// for a string that is no uid of the class.
    pub fn convert_to_php_value(&self, value: &Value) -> Result<Value, ConversionError> {
        if value.is_null() || is_uid(value) {
            return Ok(value.clone());
        }
        let Value::String(text) = value else {
            return Err(self.invalid_type(value));
        };
        match self.uid_class.parse(text.as_bytes()) {
            Ok(uid) => Ok(UidValue::value(uid)),
            Err(error) => Err(self.not_convertible(value, error)),
        }
    }

    /// `convertToDatabaseValue($value, $platform)`.
    ///
    /// # Errors
    ///
    /// `InvalidType` for a value that is neither a uid nor a string,
    /// `ValueNotConvertible` for a string that is no uid of the class.
    pub fn convert_to_database_value(
        &self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        let to_string = if has_native_guid_type(platform).map_err(|e| thrown(&e))? {
            "toRfc4122"
        } else {
            "toBinary"
        };

        if let Value::Object(object) = value
            && object.instance_of(ABSTRACT_UID)
        {
            return call(value, to_string);
        }

        if value.is_null() || matches!(value, Value::String(s) if s.as_bytes().is_empty()) {
            return Ok(Value::Null);
        }

        let Value::String(text) = value else {
            return Err(self.invalid_type(value));
        };
        match self.uid_class.parse(text.as_bytes()) {
            Ok(uid) => call(&UidValue::value(uid), to_string),
            Err(error) => Err(self.not_convertible(value, error)),
        }
    }

    /// `requiresSQLCommentHint($platform)`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "a PHP instance method")]
    pub const fn requires_sql_comment_hint(&self, _platform: &dyn AbstractPlatform) -> bool {
        true
    }

    /// `throwInvalidType($value)`.
    fn invalid_type(&self, value: &Value) -> ConversionError {
        ConversionException::invalid_type(value, self.name, &["null", "string", ABSTRACT_UID], None)
            .into()
    }

    /// `throwValueNotConvertible($value, $previous)`: for the
    /// `InvalidArgumentException` of `fromString()`; another exception
    /// passes through.
    fn not_convertible(&self, value: &Value, error: UidError) -> ConversionError {
        if !error.is_a("InvalidArgumentException") {
            return ConversionError::Thrown(uid_thrown(&error));
        }
        match ConversionException::value_not_convertible(
            value,
            self.name,
            None,
            Some(Arc::new(error)),
        ) {
            Ok(exception) => exception.into(),
            Err(thrown) => ConversionError::Thrown(thrown),
        }
    }
}

/// `$value instanceof AbstractUid`.
fn is_uid(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.instance_of(ABSTRACT_UID))
}

/// `$value->$method()`.
fn call(value: &Value, method: &str) -> Result<Value, ConversionError> {
    let Some(object) = value.as_object() else {
        return Ok(Value::Null);
    };
    match object.call_method(method, &[]) {
        Some(result) => result.map_err(ConversionError::Thrown),
        None => Err(ConversionError::Thrown(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", object.class()),
            0,
        ))),
    }
}

/// `hasNativeGuidType($platform)`: the platform's GUID declaration is not
/// its `CHAR(36)` string declaration.
fn has_native_guid_type(platform: &dyn AbstractPlatform) -> Result<bool, Exception> {
    Ok(platform.get_guid_type_declaration_sql(&PhpArray::new())?
        != platform
            .get_string_type_declaration_sql(&php_array!["fixed" => true, "length" => 36_i64])?)
}

/// A DBAL exception of the platform, as a thrown value.
fn thrown(error: &Exception) -> ConversionError {
    ConversionError::Thrown(Thrown::new(error.class(), error.message().clone(), 0))
}

/// A uid exception other than `InvalidArgumentException`, thrown.
fn uid_thrown(error: &UidError) -> Thrown {
    Thrown::new(error.class().name(), error.message(), 0)
}

/// The `AbstractUidType` subclasses besides `UuidType` and `UlidType`.
fn subclasses() -> &'static RwLock<HashSet<&'static str>> {
    static SUBCLASSES: OnceLock<RwLock<HashSet<&'static str>>> = OnceLock::new();
    SUBCLASSES.get_or_init(RwLock::default)
}

/// Declares `class` as a subclass of `AbstractUidType`, as a PHP
/// `class ... extends AbstractUidType` does.
pub fn declare_subclass(class: &'static str) {
    subclasses()
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class);
}

/// `is_subclass_of($class, AbstractUidType::class)`.
#[must_use]
pub fn is_subclass(class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    [super::uuid_type::CLASS, super::ulid_type::CLASS]
        .iter()
        .any(|known| known.eq_ignore_ascii_case(class))
        || subclasses()
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|known| known.eq_ignore_ascii_case(class))
}

/// The DBAL `Type` of a uid type: the conversions above, under `class`.
#[derive(Debug, Clone, Copy)]
pub struct UidDbalType {
    class: &'static str,
    uid_type: AbstractUidType,
}

impl UidDbalType {
    /// The type of class `class`.
    #[must_use]
    pub const fn new(class: &'static str, uid_type: AbstractUidType) -> Self {
        Self { class, uid_type }
    }

    /// The uid type.
    #[must_use]
    pub const fn uid_type(&self) -> &AbstractUidType {
        &self.uid_type
    }
}

impl Type for UidDbalType {
    fn class(&self) -> &str {
        self.class
    }

    fn convert_to_database_value(
        &self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        self.uid_type.convert_to_database_value(value, platform)
    }

    fn convert_to_php_value(
        &self,
        value: &Value,
        _platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        self.uid_type.convert_to_php_value(value)
    }

    fn get_sql_declaration(
        &self,
        column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        self.uid_type.get_sql_declaration(column, platform)
    }
}
