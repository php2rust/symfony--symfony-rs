//! Port of
//! Symfony\Component\ObjectMapper\DependencyInjection\ReverseMappingPass.php:
//! gives the reverse class metadata factory the class map that the
//! `object_mapper.map` resource tags declare (source class to target
//! classes).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper DependencyInjection/ReverseMappingPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `final class ReverseMappingPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ReverseMappingPass;

impl ReverseMappingPass {
    /// `ReverseMappingPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\ObjectMapper\\DependencyInjection\\ReverseMappingPass";

    /// `new ReverseMappingPass()`.
    pub const fn new() -> Self {
        Self
    }
}

fn text(tag: &PhpArray, key: &str) -> Option<Value> {
    tag.get(&Key::from(key)).filter(|v| !v.is_null()).cloned()
}

impl CompilerPassInterface for ReverseMappingPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("object_mapper.metadata_factory.reverse_class") {
            return Ok(());
        }
        let factory = container.get_definition("object_mapper.metadata_factory.reverse_class")?;
        let mut classes = PhpArray::new();
        for tags in container
            .find_tagged_resource_ids("object_mapper.map", false)?
            .values()
        {
            for tag in tags.values() {
                let Value::Array(tag) = tag else {
                    continue;
                };
                let (Some(source), Some(target)) = (text(tag, "source"), text(tag, "target"))
                else {
                    continue;
                };
                let Some(source_key) = Key::from_value(&source) else {
                    continue;
                };
                let mut targets = match classes.get(&source_key) {
                    Some(Value::Array(list)) => list.clone(),
                    _ => PhpArray::new(),
                };
                if !targets.values().any(|t| t.identical(&target)) {
                    targets.push(target).ok();
                }
                classes.insert(source_key, Value::Array(targets));
            }
        }
        factory.replace_argument(1, Value::Array(classes.clone()))?;
        if container.has_definition("object_mapper.metadata.cache_warmer") {
            container
                .get_definition("object_mapper.metadata.cache_warmer")?
                .replace_argument(0, Value::Array(classes))?;
        }
        Ok(())
    }
}
