//! Port of Symfony\Component\Routing\DependencyInjection\RoutingResolverPass.php:
//! adds the services tagged `routing.loader` to the `routing.resolver`
//! loader resolver, by priority.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing DependencyInjection/RoutingResolverPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, find_and_sort_tagged_services,
};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `class RoutingResolverPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RoutingResolverPass;

impl RoutingResolverPass {
    /// `RoutingResolverPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Routing\\DependencyInjection\\RoutingResolverPass";

    /// `new RoutingResolverPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RoutingResolverPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("routing.resolver") {
            return Ok(());
        }

        let definition = container.get_definition("routing.resolver")?;

        for id in find_and_sort_tagged_services("routing.loader", container, &[])?.values() {
            // `new Reference($id)`: `$id` is a reference, cast to its id.
            let id = Reference::from_value(id).map_or_else(String::new, ToString::to_string);
            definition.add_method_call(
                "addLoader",
                PhpArray::list([Value::from(Reference::new(&id))]),
                false,
            )?;
        }
        Ok(())
    }
}
