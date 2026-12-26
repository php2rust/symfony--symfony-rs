//! Port of symfony/json-streamer DependencyInjection/CheckTypeInfoPass.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer DependencyInjection/CheckTypeInfoPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::definition::DefinitionError;
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_type_info::services::{TYPE_CONTEXT_FACTORY, TYPE_RESOLVER_INTERFACE};

/// Reports the `TypeInfo` services that `JsonStreamer` needs as missing.
///
/// Without this pass, the container only complains about a non-existent
/// `type_info.resolver` service, which says nothing about `TypeInfo`
/// being disabled. (`TypeInfo` is always there: this crate needs it.)
#[derive(Debug, Clone, Copy, Default)]
pub struct CheckTypeInfoPass;

impl CheckTypeInfoPass {
    /// `CheckTypeInfoPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\JsonStreamer\\DependencyInjection\\CheckTypeInfoPass";

    /// `new CheckTypeInfoPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for CheckTypeInfoPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has("json_streamer.stream_writer") || container.has("type_info.resolver") {
            return Ok(());
        }
        for (id, class) in [
            ("type_info.resolver", TYPE_RESOLVER_INTERFACE),
            ("type_info.type_context_factory", TYPE_CONTEXT_FACTORY),
        ] {
            if !container.has(id) {
                container
                    .register(id, Some(class))?
                    .add_error(DefinitionError::Text(
                        "JsonStreamer support cannot be enabled as the TypeInfo component is not enabled. Try setting \"type_info.enabled\" to true.".to_owned(),
                    ));
            }
        }
        Ok(())
    }
}
