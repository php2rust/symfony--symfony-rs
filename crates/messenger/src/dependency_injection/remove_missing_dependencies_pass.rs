//! Port of `RemoveMissingDependenciesPass.php`: the middleware whose
//! services were dropped leave the buses.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger DependencyInjection/RemoveMissingDependenciesPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::bundle_support::config;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `RemoveMissingDependenciesPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveMissingDependenciesPass;

impl CompilerPassInterface for RemoveMissingDependenciesPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Messenger\\DependencyInjection\\RemoveMissingDependenciesPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let dropped: Vec<&str> = ["deduplicate_middleware", "traceable"]
            .into_iter()
            .filter(|name| !container.has_definition(&format!("messenger.middleware.{name}")))
            .collect();

        if dropped.is_empty() {
            return Ok(());
        }

        for bus_id in container
            .find_tagged_service_ids("messenger.bus", false)?
            .keys()
        {
            let bus_middleware = format!("{bus_id}.middleware");
            if !container.has_parameter(&bus_middleware) {
                continue;
            }

            let middleware = container.get_parameter(&bus_middleware)?;
            let kept = middleware.as_array().map_or_default(|middleware| {
                PhpArray::list(
                    middleware
                        .values()
                        .filter(|item| {
                            !matches!(config::at(item, "id"), Value::String(id)
                                if dropped.iter().any(|name| name.as_bytes() == id.as_bytes()))
                        })
                        .cloned(),
                )
            });
            container.set_parameter(&bus_middleware, Value::Array(kept))?;
        }
        Ok(())
    }
}
