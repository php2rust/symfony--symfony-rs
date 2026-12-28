//! Port of Symfony\Bridge\Doctrine\Types\UlidType: the `ulid` type, of
//! `Ulid` objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Types/UlidType.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_dbal::Exception;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::{ConversionError, Type, TypeClass, TypeConstructor};

use super::abstract_uid_type::{AbstractUidType, UidClass, UidDbalType};

/// `UlidType::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\Types\\UlidType";

/// `UlidType::NAME`.
pub const NAME: &str = "ulid";

/// `new UlidType()`.
#[must_use]
pub const fn ulid_type() -> UidDbalType {
    UidDbalType::new(AbstractUidType::new(CLASS, UidClass::Ulid).named(NAME))
}

/// `UlidType::class` as `Type::addType()` takes it.
pub const ULID_TYPE: TypeClass = TypeClass {
    name: CLASS,
    constructor: TypeConstructor::New(construct),
};

#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of `TypeConstructor::New`"
)]
fn construct() -> Result<Arc<dyn Type>, Thrown> {
    Ok(Arc::new(ulid_type()))
}

/// `final class UlidType extends AbstractUidType`, as a unit type: the same
/// type as [`ulid_type()`].
#[derive(Debug, Clone, Copy, Default)]
pub struct UlidType;

impl UlidType {
    /// `UlidType::NAME`.
    pub const NAME: &'static str = NAME;

    /// `getName()`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "a PHP instance method")]
    pub const fn get_name(self) -> &'static str {
        NAME
    }
}

impl Type for UlidType {
    fn class(&self) -> &str {
        CLASS
    }

    fn convert_to_database_value(
        &self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        ulid_type().convert_to_database_value(value, platform)
    }

    fn convert_to_php_value(
        &self,
        value: &Value,
        platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        ulid_type().convert_to_php_value(value, platform)
    }

    fn get_sql_declaration(
        &self,
        column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        ulid_type().get_sql_declaration(column, platform)
    }
}
