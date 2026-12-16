//! Port of `Symfony\Bridge\Doctrine\Types\UlidType`: the `ulid` DBAL type.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Types/UlidType.php

use php_value::{PhpArray, PhpString, Value};
use php2rust_doctrine_dbal::Exception;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::{ConversionError, Type};

use super::abstract_uid_type::{AbstractUidType, UidClass};

/// `UlidType::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\Types\\UlidType";

/// `final class UlidType extends AbstractUidType`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UlidType;

impl UlidType {
    /// `UlidType::NAME`.
    pub const NAME: &'static str = "ulid";

    const UID: AbstractUidType = AbstractUidType {
        name: Self::NAME,
        uid_class: UidClass::Ulid,
    };

    /// `getName()`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "a PHP instance method")]
    pub const fn get_name(self) -> &'static str {
        Self::NAME
    }

    /// `requiresSQLCommentHint($platform)`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "a PHP instance method")]
    pub const fn requires_sql_comment_hint(self) -> bool {
        AbstractUidType::requires_sql_comment_hint()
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
        Self::UID.convert_to_database_value(value, platform)
    }

    fn convert_to_php_value(
        &self,
        value: &Value,
        _platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        Self::UID.convert_to_php_value(value)
    }

    fn get_sql_declaration(
        &self,
        column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        AbstractUidType::get_sql_declaration(column, platform)
    }
}
