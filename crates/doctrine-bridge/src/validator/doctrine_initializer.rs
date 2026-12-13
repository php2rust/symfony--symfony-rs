//! Port of Symfony\Bridge\Doctrine\Validator\DoctrineInitializer:
//! automatically loads proxy object before validation.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Validator/DoctrineInitializer.php

use std::fmt;
use std::sync::Arc;

use php_value::Object;
use php2rust_doctrine_persistence::ManagerRegistry;
use symfony_validator::Error;
use symfony_validator::object_initializer_interface::ObjectInitializerInterface;

/// `class DoctrineInitializer implements ObjectInitializerInterface`.
pub struct DoctrineInitializer {
    registry: Arc<dyn ManagerRegistry>,
}

impl fmt::Debug for DoctrineInitializer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DoctrineInitializer")
            .finish_non_exhaustive()
    }
}

impl DoctrineInitializer {
    /// `DoctrineInitializer::class`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Doctrine\\Validator\\DoctrineInitializer";

    /// `new DoctrineInitializer($registry)`.
    pub fn new(registry: Arc<dyn ManagerRegistry>) -> Self {
        Self { registry }
    }
}

impl ObjectInitializerInterface for DoctrineInitializer {
    fn initialize(&self, object: &Object) -> Result<(), Error> {
        if let Some(manager) = self
            .registry
            .get_manager_for_class(object.class())
            .map_err(Error::php)?
        {
            manager.initialize_object(object).map_err(Error::php)?;
        }
        Ok(())
    }
}
