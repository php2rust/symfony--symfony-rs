//! Port of Symfony\Component\Cache\DependencyInjection\CachePoolPrunerPass.php:
//! gives the `cache:pool:prune` command the pools it can prune.
//!
//! `implementsInterface(PruneableInterface::class)` asks the container's
//! class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache DependencyInjection/CachePoolPrunerPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use super::{PRUNEABLE_INTERFACE, attribute, first_attributes};

/// `class CachePoolPrunerPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CachePoolPrunerPass;

impl CachePoolPrunerPass {
    /// `CachePoolPrunerPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Cache\\DependencyInjection\\CachePoolPrunerPass";

    /// `new CachePoolPrunerPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `$container->getReflectionClass($class, false)?->implementsInterface(PruneableInterface::class)`.
pub(crate) fn implements_pruneable(
    container: &mut ContainerBuilder,
    class: Option<&str>,
) -> Result<Option<bool>> {
    let Some(reflection) = container.get_reflection_class(class, false)? else {
        return Ok(None);
    };
    Ok(Some(
        container
            .class_registry()
            .is_a(&reflection.name, PRUNEABLE_INTERFACE),
    ))
}

impl CompilerPassInterface for CachePoolPrunerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("console.command.cache_pool_prune") {
            return Ok(());
        }

        let mut services = PhpArray::new();

        let tagged = container.find_tagged_service_ids("cache.pool", false)?;
        for (id, tags) in tagged.iter() {
            let attributes = first_attributes(tags);
            let pruneable = if let Some(pruneable) = attribute(&attributes, "pruneable") {
                pruneable.is_truthy()
            } else {
                let class = container.get_definition(id)?.class();
                implements_pruneable(container, class.as_deref())?.unwrap_or(false)
            };
            if pruneable {
                let name = attribute(&attributes, "name").unwrap_or_else(|| Value::from(id));
                let key = Key::from_value(&name).unwrap_or_else(|| Key::from(id));
                services.insert(key, Value::from(Reference::new(id)));
            }
        }

        container
            .get_definition("console.command.cache_pool_prune")?
            .replace_argument(0, Value::from(IteratorArgument::new(services)))?;
        Ok(())
    }
}
