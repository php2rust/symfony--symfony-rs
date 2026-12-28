//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\DefaultCachePoolsPass.php:
//! wires and checks the services that depend on the cache pools, which
//! only `CacheBundle` can register.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/DefaultCachePoolsPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, Reference, Result};

use crate::string_of;

/// `DefaultCachePoolsPass`.
#[derive(Debug, Clone, Default)]
pub struct DefaultCachePoolsPass;

impl DefaultCachePoolsPass {
    /// `DefaultCachePoolsPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\DefaultCachePoolsPass";

    /// `new DefaultCachePoolsPass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `null !== $tag && !isset($tag['default_lifetime'])` of a pool's first
/// `cache.pool` tag.
pub(super) fn lacks_default_lifetime(tags: &PhpArray) -> bool {
    tags.get(&Key::Int(0))
        .and_then(Value::as_array)
        .is_some_and(|tag| {
            tag.get(&Key::from("default_lifetime"))
                .is_none_or(Value::is_null)
        })
}

/// The error of a claim check pool that keeps its items for ever.
pub(super) fn no_default_lifetime(pool: &str, transport: &str) -> Error {
    Error::logic(format!(
        "The cache pool \"{pool}\" used by Messenger transport \"{transport}\" for claim checks must define a \"default_lifetime\"."
    ))
}

impl CompilerPassInterface for DefaultCachePoolsPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if container.has_definition("session.abstract_handler") {
            let handler = container.get_definition("session.abstract_handler")?;
            let dsn = handler.argument(0)?;

            // reuse the connection of the cache pool built from the same DSN, when there is one
            if matches!(dsn, Value::String(_)) {
                let id = format!(".cache_connection.{}", ContainerBuilder::hash(&dsn));
                if container.has_definition(&id) {
                    handler.replace_argument(0, Reference::new(id))?;
                }
            }
        }

        if !container.has_parameter(".messenger.claim_check_pools") {
            return Ok(());
        }

        let claim_check_pools = container.get_parameter(".messenger.claim_check_pools")?;
        container
            .get_parameter_bag_mut()
            .remove(".messenger.claim_check_pools")?;

        for (pool, transport) in claim_check_pools.as_array().into_iter().flatten() {
            let pool = string_of(&pool.to_value());
            if !container.has_definition(&pool) {
                continue;
            }

            if lacks_default_lifetime(&container.get_definition(&pool)?.tag("cache.pool")) {
                return Err(no_default_lifetime(&pool, &string_of(transport)));
            }
        }
        Ok(())
    }
}
