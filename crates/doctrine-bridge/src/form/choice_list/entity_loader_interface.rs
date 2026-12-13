//! Port of Symfony\Bridge\Doctrine\Form\ChoiceList\EntityLoaderInterface.php:
//! custom loader for entities in the choice list.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Form/ChoiceList/EntityLoaderInterface.php

#![expect(
    clippy::disallowed_types,
    reason = "a loader is shared by the choice loaders that use it (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::PhpArray;
use symfony_form::exception::Error;

/// `interface EntityLoaderInterface`.
pub trait EntityLoaderInterface: Send + Sync {
    /// `getEntities()`: an array of entities that are valid choices in the
    /// corresponding choice list.
    ///
    /// # Errors
    ///
    /// What the query throws.
    fn get_entities(&self) -> Result<PhpArray, Error>;

    /// `getEntitiesByIds($identifier, $values)`: an array of entities
    /// matching the given identifiers.
    ///
    /// # Errors
    ///
    /// What the query throws.
    fn get_entities_by_ids(&self, identifier: &str, values: &PhpArray) -> Result<PhpArray, Error>;
}

/// A shared entity loader.
pub type EntityLoaderRef = Arc<dyn EntityLoaderInterface>;
