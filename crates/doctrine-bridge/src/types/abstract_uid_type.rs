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

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, php_array};
use php2rust_doctrine_dbal::exception::Exception;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::{ConversionError, ConversionException, Type};
use symfony_uid::uuid::{Static, UuidClass};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Error as UidError, Ulid, Uuid};

use super::platform_helper::has_native_guid_type;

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
    /// A subclass of a versioned UUID class (a test's `DummyUuidV7`), by
    /// its parent and its class name.
    UuidVersionSubclass(UuidClass, &'static str),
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
            Self::UuidVersionSubclass(parent, class) => Uid::Uuid(Uuid::from_string_as(
                Static::SubclassOf(parent, class),
                value,
            )?),
        })
    }

    /// `$this->getUidClass()`.
    const fn name(self) -> &'static str {
        match self {
            Self::Uuid => "Symfony\\Component\\Uid\\Uuid",
            Self::Ulid => "Symfony\\Component\\Uid\\Ulid",
            Self::UuidSubclass(class) | Self::UuidVersionSubclass(_, class) => class,
        }
    }
}

/// `AbstractUidType`: the conversions of a uid type, by its class, its uid
/// class (`getUidClass()`) and, when it has one, its name (`getName()`,
/// which doctrine/dbal 4 does not ask for).
#[derive(Debug, Clone, Copy)]
pub struct AbstractUidType {
    class: &'static str,
    uid_class: UidClass,
    name: Option<&'static str>,
}

impl AbstractUidType {
    /// The uid type of class `class` over `uid_class`, without a name.
    #[must_use]
    pub const fn new(class: &'static str, uid_class: UidClass) -> Self {
        Self {
            class,
            uid_class,
            name: None,
        }
    }

    /// The same type with a `getName()`.
    #[must_use]
    pub const fn named(self, name: &'static str) -> Self {
        Self {
            name: Some(name),
            ..self
        }
    }

    /// `getName()`, of a type that has the method.
    #[must_use]
    pub const fn get_name(&self) -> Option<&'static str> {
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
            let uid = call(value, to_string)?;

            if !object.instance_of(self.uid_class.name()) {
                let text = uid.to_php_string().unwrap_or_default();
                if let Err(error) = self.uid_class.parse(text.as_bytes()) {
                    return Err(self.not_convertible(value, error));
                }
            }

            return Ok(uid);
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
        ConversionException::invalid_type(
            value,
            self.class,
            &["null", "string", ABSTRACT_UID],
            None,
        )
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
            self.class,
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

/// The DBAL `Type` of a uid type: the conversions above.
#[derive(Debug, Clone, Copy)]
pub struct UidDbalType {
    uid_type: AbstractUidType,
}

impl UidDbalType {
    /// The DBAL type of `uid_type`.
    #[must_use]
    pub const fn new(uid_type: AbstractUidType) -> Self {
        Self { uid_type }
    }

    /// The uid type.
    #[must_use]
    pub const fn uid_type(&self) -> &AbstractUidType {
        &self.uid_type
    }
}

impl Type for UidDbalType {
    fn class(&self) -> &str {
        self.uid_type.class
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
