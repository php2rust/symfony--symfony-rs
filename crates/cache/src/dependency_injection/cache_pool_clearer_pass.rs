//! Port of Symfony\Component\Cache\DependencyInjection\CachePoolClearerPass.php:
//! keeps in each clearer only the pools that are still defined, and
//! drops the `cache.prefix.seed` parameter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache DependencyInjection/CachePoolClearerPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use super::id_string;

/// `class CachePoolClearerPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CachePoolClearerPass;

impl CachePoolClearerPass {
    /// `CachePoolClearerPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Cache\\DependencyInjection\\CachePoolClearerPass";

    /// `new CachePoolClearerPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for CachePoolClearerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        container
            .get_parameter_bag_mut()
            .remove("cache.prefix.seed")?;

        let tagged = container.find_tagged_service_ids("cache.pool.clearer", false)?;
        for (id, _) in tagged.iter() {
            let clearer = container.get_definition(id)?;
            let mut pools = PhpArray::new();
            if let Value::Array(argument) = clearer.argument(0)? {
                for (name, reference) in argument.iter() {
                    let reference = id_string(reference);
                    if container.has_definition(&reference) {
                        pools.insert(name.clone(), Value::from(Reference::new(&reference)));
                    }
                }
            }
            clearer.replace_argument(0, Value::Array(pools))?;
        }
        Ok(())
    }
}
