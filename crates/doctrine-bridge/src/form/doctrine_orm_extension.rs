//! Port of Symfony\Bridge\Doctrine\Form\DoctrineOrmExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Form/DoctrineOrmExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "the registry is shared with the types and the guesser (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php2rust_doctrine_persistence::ManagerRegistry;
use symfony_form::abstract_extension::{AbstractExtension, ExtensionLoader};
use symfony_form::exception::Error;
use symfony_form::form_type_guesser_interface::FormTypeGuesserRef;
use symfony_form::form_type_interface::FormTypeRef;

use super::doctrine_orm_type_guesser::DoctrineOrmTypeGuesser;
use super::types::EntityType;

/// `DoctrineOrmExtension`: an [`AbstractExtension`] over
/// [`DoctrineOrmLoader`].
pub type DoctrineOrmExtension = AbstractExtension<DoctrineOrmLoader>;

/// The types and the guesser of `DoctrineOrmExtension`.
pub struct DoctrineOrmLoader {
    registry: Arc<dyn ManagerRegistry>,
}

impl std::fmt::Debug for DoctrineOrmLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DoctrineOrmLoader").finish_non_exhaustive()
    }
}

impl ExtensionLoader for DoctrineOrmLoader {
    fn load_types(&self) -> Result<Vec<FormTypeRef>, Error> {
        Ok(vec![Arc::new(EntityType::new(Arc::clone(&self.registry)))])
    }

    fn load_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error> {
        Ok(Some(Arc::new(DoctrineOrmTypeGuesser::new(Arc::clone(&self.registry)))))
    }
}

/// `new DoctrineOrmExtension($registry)`.
pub fn doctrine_orm_extension(registry: Arc<dyn ManagerRegistry>) -> DoctrineOrmExtension {
    AbstractExtension::new(DoctrineOrmLoader { registry })
}
