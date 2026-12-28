//! Port of Symfony\Bundle\TwigBundle\DependencyInjection\Compiler\RuntimeLoaderPass.php:
//! gives the runtime loader a service locator of the `twig.runtime`
//! services, by class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle DependencyInjection/Compiler/RuntimeLoaderPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `class RuntimeLoaderPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Default)]
pub struct RuntimeLoaderPass;

impl RuntimeLoaderPass {
    /// `RuntimeLoaderPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\TwigBundle\\DependencyInjection\\Compiler\\RuntimeLoaderPass";

    /// `new RuntimeLoaderPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RuntimeLoaderPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("twig.runtime_loader") {
            return Ok(());
        }

        let definition = container.get_definition("twig.runtime_loader")?;
        let mut mapping = PhpArray::new();
        for id in container
            .find_tagged_service_ids("twig.runtime", true)?
            .keys()
        {
            let def = container.get_definition(id)?;
            // `$mapping[$def->getClass()]`: a null class is the key "".
            let class = def.class().unwrap_or_default();
            mapping.insert(
                Key::from(PhpString::from(class.as_str())),
                Value::from(Reference::new(id)),
            );
        }

        let locator = ServiceLocatorTagPass::register(container, &mapping, None)?;
        definition.replace_argument(0, Value::from(locator))?;
        Ok(())
    }
}
