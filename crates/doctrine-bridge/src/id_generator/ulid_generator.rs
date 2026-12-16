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

use php_value::{Thrown, Value};
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use symfony_uid::factory::UlidFactory;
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

    /// `generateId($em, $entity)`.
    ///
    /// # Errors
    ///
    /// What the factory throws.
    pub fn generate_id(
        &self,
        _em: &dyn EntityManagerInterface,
        _entity: &Value,
    ) -> std::result::Result<Ulid, Thrown> {
        match &self.factory {
            Some(factory) => factory.create(),
            None => Ulid::new(None),
        }
        .map_err(|e| thrown(&e))
    }
}
