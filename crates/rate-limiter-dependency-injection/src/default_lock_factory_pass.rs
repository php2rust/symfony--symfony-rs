//! Port of DefaultLockFactoryPass.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter DependencyInjection/DefaultLockFactoryPass.php

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::bundle_support::config::key;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, Reference, Result};

/// The parameter with the services that wait for the default lock factory:
/// `id => [argument, what requires it or null]`.
pub(crate) const LOCK_FACTORIES: &str = ".rate_limiter.lock_factories";

/// Wires the services that depend on the default lock factory, which only
/// `LockBundle` can register.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultLockFactoryPass;

impl CompilerPassInterface for DefaultLockFactoryPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\RateLimiter\\DependencyInjection\\DefaultLockFactoryPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_parameter(LOCK_FACTORIES) {
            return Ok(());
        }
        let has_default_factory = container.has_alias("lock.factory");
        let lock_factories = container.get_parameter(LOCK_FACTORIES)?;
        container.get_parameter_bag_mut().remove(LOCK_FACTORIES)?;

        for (id, wiring) in lock_factories.as_array().into_iter().flatten() {
            let wiring = wiring.as_array().cloned().unwrap_or_default();
            let get = |position: i64| wiring.get(&position.into()).cloned().unwrap_or_default();
            let (index, required_by) = (get(0), get(1));
            if has_default_factory {
                let index = if let Value::Int(index) = index {
                    index
                } else {
                    0
                };
                container
                    .get_definition(&key(id))?
                    .replace_argument(index, Reference::new("lock.factory"))?;
            } else if let Value::String(required_by) = required_by {
                return Err(Error::logic(format!(
                    "{} requires the Lock component to be configured.",
                    required_by.to_string_lossy()
                )));
            }
        }
        Ok(())
    }
}
