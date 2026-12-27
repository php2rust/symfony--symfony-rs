//! Port of RemovePropertyAccessCachePass.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-access DependencyInjection/RemovePropertyAccessCachePass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// Removes the cache pool of the property accessor when no system pool is
/// available.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemovePropertyAccessCachePass;

impl CompilerPassInterface for RemovePropertyAccessCachePass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\PropertyAccess\\DependencyInjection\\RemovePropertyAccessCachePass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("cache.system") {
            container.remove_definition("cache.property_access");
        }
        Ok(())
    }
}
