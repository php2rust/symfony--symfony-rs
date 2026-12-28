//! Port of Symfony\Bridge\Doctrine\IdGenerator\UlidGenerator.php.
//!
//! The `UlidFactory` argument is a [`UlidFactoryInterface`], so that a
//! test can give a stub, as PHPUnit's `createStub(UlidFactory::class)`
//! does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge IdGenerator/UlidGenerator.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Thrown, Value};
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::id::AbstractIdGenerator;
use symfony_uid::factory::UlidFactory;
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Result, Ulid};

use super::thrown;

/// `UlidGenerator::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\IdGenerator\\UlidGenerator";

/// The `create()` of symfony/uid's `UlidFactory`.
pub trait UlidFactoryInterface: Send + Sync {
    /// `create()`.
    ///
    /// # Errors
    ///
    /// What the factory throws.
    fn create(&self) -> Result<Ulid>;
}

impl UlidFactoryInterface for UlidFactory {
    fn create(&self) -> Result<Ulid> {
        Self::create(*self, None)
    }
}

/// `final class UlidGenerator extends AbstractIdGenerator`.
#[derive(Clone, Default)]
pub struct UlidGenerator {
    factory: Option<Arc<dyn UlidFactoryInterface>>,
}

impl fmt::Debug for UlidGenerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(CLASS)
    }
}

impl UlidGenerator {
    /// `new UlidGenerator($factory)`.
    #[must_use]
    pub fn new(factory: Option<Arc<dyn UlidFactoryInterface>>) -> Self {
        Self { factory }
    }

    /// `generateId($em, $entity)`: the `Symfony\Component\Uid\Ulid`
    /// object, as a PHP value.
    ///
    /// # Errors
    ///
    /// What the factory throws.
    pub fn generate_id(
        &self,
        _em: &dyn EntityManagerInterface,
        _entity: &Value,
    ) -> std::result::Result<Value, Thrown> {
        let ulid = match &self.factory {
            Some(factory) => factory.create(),
            None => Ulid::new(None),
        }
        .map_err(|e| thrown(&e))?;
        Ok(UidValue::value(Uid::Ulid(ulid)))
    }
}

/// `extends AbstractIdGenerator`: `generateId()` gives the
/// `Symfony\Component\Uid\Ulid` object, for the ORM to set on the
/// entity (a pre-insert generator).
impl AbstractIdGenerator for UlidGenerator {
    fn generate_id(
        &self,
        em: &dyn EntityManagerInterface,
        entity: Option<&Object>,
    ) -> std::result::Result<Value, Thrown> {
        let entity = entity.map_or(Value::Null, |entity| Value::Object(entity.clone()));
        Self::generate_id(self, em, &entity)
    }
}
