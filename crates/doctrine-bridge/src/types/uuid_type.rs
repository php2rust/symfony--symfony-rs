//! Port of Symfony\Bridge\Doctrine\Types\UuidType: the `uuid` type, of
//! `Uuid` objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Types/UuidType.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_dbal::Exception;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::{ConversionError, Type, TypeClass, TypeConstructor};

use super::abstract_uid_type::{AbstractUidType, UidClass, UidDbalType};

/// `UuidType::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\Types\\UuidType";

/// `UuidType::NAME`.
pub const NAME: &str = "uuid";

/// `new UuidType()`.
#[must_use]
pub const fn uuid_type() -> UidDbalType {
    UidDbalType::new(AbstractUidType::new(CLASS, UidClass::Uuid).named(NAME))
}

/// `UuidType::class` as `Type::addType()` takes it.
pub const UUID_TYPE: TypeClass = TypeClass {
    name: CLASS,
    constructor: TypeConstructor::New(construct),
};

#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of `TypeConstructor::New`"
)]
fn construct() -> Result<Arc<dyn Type>, Thrown> {
    Ok(Arc::new(uuid_type()))
}

/// `final class UuidType extends AbstractUidType`, as a unit type: the same
/// type as [`uuid_type()`].
#[derive(Debug, Clone, Copy, Default)]
pub struct UuidType;

impl UuidType {
    /// `UuidType::NAME`.
    pub const NAME: &'static str = NAME;

    /// `getName()`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "a PHP instance method")]
    pub const fn get_name(self) -> &'static str {
        NAME
    }
}

impl Type for UuidType {
    fn class(&self) -> &str {
        CLASS
    }

    fn convert_to_database_value(
        &self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        uuid_type().convert_to_database_value(value, platform)
    }

    fn convert_to_php_value(
        &self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        uuid_type().convert_to_php_value(value, platform)
    }

    fn get_sql_declaration(
        &self,
        column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        uuid_type().get_sql_declaration(column, platform)
    }
}
