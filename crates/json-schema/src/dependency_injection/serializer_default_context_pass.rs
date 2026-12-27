//! Port of Symfony\Component\JsonSchema\DependencyInjection\SerializerDefaultContextPass.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema DependencyInjection/SerializerDefaultContextPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

const RESOLVER: &str = "json_schema.class_schema_resolver.native";
const DEFAULT_CONTEXT: &str = "serializer.default_context";

/// `final class SerializerDefaultContextPass implements
/// CompilerPassInterface` (`@internal`): gives the default context of the
/// serializer to the native class schema resolver, so that dates and UIDs
/// are described as the serializer writes them.
#[derive(Debug, Clone, Copy, Default)]
pub struct SerializerDefaultContextPass;

impl SerializerDefaultContextPass {
    /// `SerializerDefaultContextPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\JsonSchema\\DependencyInjection\\SerializerDefaultContextPass";
}

impl CompilerPassInterface for SerializerDefaultContextPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition(RESOLVER) || !container.has_parameter(DEFAULT_CONTEXT) {
            return Ok(());
        }
        let default_context = container.get_parameter(DEFAULT_CONTEXT)?;
        container
            .get_definition(RESOLVER)?
            .replace_argument(0, default_context)?;
        Ok(())
    }
}
