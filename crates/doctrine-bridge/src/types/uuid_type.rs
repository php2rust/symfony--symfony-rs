//! Port of Symfony\Bridge\Doctrine\Types\UuidType: the `uuid` type, of
//! `Uuid` objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Types/UuidType.php

use std::sync::Arc;

use php_value::Thrown;
use php2rust_doctrine_dbal::types::{Type, TypeClass};

use super::abstract_uid_type::{AbstractUidType, UidClass, UidDbalType};

/// `UuidType::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\Types\\UuidType";

/// `UuidType::NAME`.
pub const NAME: &str = "uuid";

/// `new UuidType()`.
#[must_use]
pub const fn uuid_type() -> UidDbalType {
    UidDbalType::new(CLASS, AbstractUidType::new(NAME, UidClass::Uuid))
}

/// `UuidType::class` as `Type::addType()` takes it.
pub const UUID_TYPE: TypeClass = TypeClass {
    name: CLASS,
    construct,
};

#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of `TypeClass::construct`"
)]
fn construct() -> Result<Arc<dyn Type>, Thrown> {
    Ok(Arc::new(uuid_type()))
}
