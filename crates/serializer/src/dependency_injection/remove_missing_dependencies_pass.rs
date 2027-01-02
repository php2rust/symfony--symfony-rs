//! Port of Symfony\Component\Serializer\DependencyInjection\RemoveMissingDependenciesPass.php:
//! drops the services that the container cannot wire, because what they
//! depend on is missing.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer DependencyInjection/RemoveMissingDependenciesPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `class RemoveMissingDependenciesPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveMissingDependenciesPass;

impl RemoveMissingDependenciesPass {
    /// `RemoveMissingDependenciesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Serializer\\DependencyInjection\\RemoveMissingDependenciesPass";

    /// `new RemoveMissingDependenciesPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RemoveMissingDependenciesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        // FrameworkBundle aliases "error_renderer" to the default renderer; the serializer-aware one
        // wins when it is available. That used to be a matter of load order inside a single extension,
        // which no longer decides anything now that the two live in different ones.
        // Any other "error_renderer" comes from the app or from another bundle and has to be kept.
        if container.has_alias("error_renderer.serializer")
            && (!container.has("error_renderer")
                || container.has_alias("error_renderer")
                    && container.get_alias("error_renderer")?.to_string()
                        == "error_renderer.default")
        {
            container.set_alias("error_renderer", "error_renderer.serializer")?;
        }

        if !container.has("property_accessor") {
            // an alias carries no tag of its own, so it cannot say what it needs
            container.remove_alias("serializer.property_accessor");
        }
        Ok(())
    }
}
