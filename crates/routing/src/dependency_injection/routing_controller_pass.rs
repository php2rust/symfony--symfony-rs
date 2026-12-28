//! Port of Symfony\Component\Routing\DependencyInjection\RoutingControllerPass.php:
//! gives `routing.loader.attribute.services` the classes of the services
//! tagged `routing.controller`, by priority and without duplicates.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing DependencyInjection/RoutingControllerPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, find_and_sort_tagged_services,
};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `final class RoutingControllerPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RoutingControllerPass;

impl RoutingControllerPass {
    /// `RoutingControllerPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Routing\\DependencyInjection\\RoutingControllerPass";

    /// `new RoutingControllerPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RoutingControllerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("routing.loader.attribute.services") {
            return Ok(());
        }

        // `$taggedClasses[$resolve($class)] = true`: keys, in first-seen order.
        let mut tagged_classes = PhpArray::new();
        for id in find_and_sort_tagged_services("routing.controller", container, &[])?.values() {
            let id = Reference::from_value(id).map_or_else(String::new, ToString::to_string);
            let class = container
                .get_definition(&id)?
                .class()
                .map_or(Value::Null, Value::from);
            let class = container.get_parameter_bag().resolve_value(&class, &[])?;
            // An array key: a null class is the key "".
            let key = Key::from_value(&class).unwrap_or_else(|| Key::from(""));
            tagged_classes.insert(key, Value::Bool(true));
        }

        // `array_keys($taggedClasses)`: numeric class names are int keys.
        let classes = tagged_classes.keys().map(|k| match k {
            Key::Int(i) => Value::Int(*i),
            Key::Str(s) => Value::String(s.clone()),
        });
        container
            .get_definition("routing.loader.attribute.services")?
            .replace_argument(0, Value::Array(PhpArray::list(classes)))?;
        Ok(())
    }
}
