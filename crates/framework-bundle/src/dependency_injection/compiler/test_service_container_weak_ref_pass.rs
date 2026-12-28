//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\TestServiceContainerWeakRefPass.php:
//! registers `test.private_services_locator`, a service locator of the
//! private services and aliases (weak references, so it keeps none of
//! them alive).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/TestServiceContainerWeakRefPass.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference, Result};

use crate::is_visible_id;

/// `TestServiceContainerWeakRefPass`.
#[derive(Debug, Clone, Default)]
pub struct TestServiceContainerWeakRefPass;

impl TestServiceContainerWeakRefPass {
    /// `TestServiceContainerWeakRefPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\TestServiceContainerWeakRefPass";

    /// `new TestServiceContainerWeakRefPass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `new Reference($id, ContainerBuilder::IGNORE_ON_UNINITIALIZED_REFERENCE)`.
fn weak(id: &str) -> Value {
    Value::from(Reference::with_behavior(
        id,
        InvalidBehavior::IgnoreUninitialized,
    ))
}

/// `$definition->getTag('container.decorator')[0]['inner'] ?? null`,
/// when truthy.
pub(crate) fn decorator_inner(tag: &PhpArray) -> Option<Value> {
    tag.get(&Key::Int(0))
        .and_then(Value::as_array)
        .and_then(|a| a.get(&Key::from("inner")))
        .filter(|v| v.is_truthy())
        .cloned()
}

impl CompilerPassInterface for TestServiceContainerWeakRefPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("test.private_services_locator") {
            return Ok(());
        }

        let mut private_services = PhpArray::new();
        let definitions = container.get_definitions().clone();

        for (id, definition) in definitions.iter() {
            if let Some(inner) = decorator_inner(&definition.tag("container.decorator")) {
                let inner = crate::id_of(&inner);
                private_services.insert(Key::from(inner.as_str()), weak(&inner));
            }
            if is_visible_id(id)
                && (definition.is_private() || definition.has_tag("container.private"))
                && !definition.has_errors()
                && !definition.is_abstract()
            {
                private_services.insert(Key::from(id), weak(id));
            }
        }

        let aliases = container.get_aliases().clone();
        for (id, alias) in aliases.iter() {
            if is_visible_id(id) && alias.is_private() {
                let mut target = alias.id();
                while let Some(next) = aliases.get(&target) {
                    target = next.id();
                }

                if let Some(definition) = definitions.get(&target)
                    && !definition.has_errors()
                    && !definition.is_abstract()
                {
                    private_services.insert(Key::from(id), weak(&target));
                }
            }
        }

        if !private_services.is_empty() {
            let id = ServiceLocatorTagPass::register(container, &private_services, None)?
                .id()
                .to_string();
            let locator = container.get_definition(&id)?;
            container
                .set_definition("test.private_services_locator", locator)?
                .set_public(true);
            container.remove_definition(&id);
        }
        Ok(())
    }
}
