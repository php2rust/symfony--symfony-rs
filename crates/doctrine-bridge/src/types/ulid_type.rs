//! Port of Symfony\Bridge\Doctrine\Types\UlidType: the `ulid` type, of
//! `Ulid` objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Types/UlidType.php

use std::sync::Arc;

use php_value::Thrown;
use php2rust_doctrine_dbal::types::{Type, TypeClass};

use super::abstract_uid_type::{AbstractUidType, UidClass, UidDbalType};

/// `UlidType::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\Types\\UlidType";

/// `UlidType::NAME`.
pub const NAME: &str = "ulid";

/// `new UlidType()`.
#[must_use]
pub const fn ulid_type() -> UidDbalType {
    UidDbalType::new(CLASS, AbstractUidType::new(NAME, UidClass::Ulid))
}

/// `UlidType::class` as `Type::addType()` takes it.
pub const ULID_TYPE: TypeClass = TypeClass {
    name: CLASS,
    construct,
};

#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of `TypeClass::construct`"
)]
fn construct() -> Result<Arc<dyn Type>, Thrown> {
    Ok(Arc::new(ulid_type()))
}
