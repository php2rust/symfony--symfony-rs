//! Port of Symfony\Bridge\Doctrine\Validator\DoctrineInitializer:
//! automatically loads proxy object before validation.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Validator/DoctrineInitializer.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;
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
        let manager = match self.registry.get_manager_for_class(object.class()) {
            // The class of an object always exists in PHP. One that is not
            // declared to the reflection (a form) is no entity.
            Err(thrown) if thrown.class == "ReflectionException" => return Ok(()),
            manager => manager.map_err(Error::php)?,
        };
        if let Some(manager) = manager {
            manager.initialize_object(object).map_err(Error::php)?;
        }
        Ok(())
    }
}
