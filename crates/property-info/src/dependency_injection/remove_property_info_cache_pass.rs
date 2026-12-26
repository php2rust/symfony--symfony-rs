//! Port of Symfony\Component\PropertyInfo\DependencyInjection\RemovePropertyInfoCachePass.php:
//! removes the caching extractor when the system cache pool is not
//! available.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info DependencyInjection/RemovePropertyInfoCachePass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `class RemovePropertyInfoCachePass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemovePropertyInfoCachePass;

impl RemovePropertyInfoCachePass {
    /// `RemovePropertyInfoCachePass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\PropertyInfo\\DependencyInjection\\RemovePropertyInfoCachePass";

    /// `new RemovePropertyInfoCachePass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RemovePropertyInfoCachePass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("cache.system") {
            for id in [
                "cache.property_info",
                "property_info.cache",
                "property_info.cache.adapter",
                "property_info.cache_warmer",
            ] {
                container.remove_definition(id);
            }
        }
        Ok(())
    }
}
