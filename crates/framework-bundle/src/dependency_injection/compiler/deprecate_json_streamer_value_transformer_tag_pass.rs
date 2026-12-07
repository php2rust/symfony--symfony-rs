//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\DeprecateJsonStreamerValueTransformerTagPass.php:
//! services tagged with the deprecated `json_streamer.value_transformer`
//! also get `json_streamer.property_value_transformer`, with a
//! deprecation.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/DeprecateJsonStreamerValueTransformerTagPass.php

use php_value::PhpArray;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_deprecation_contracts::trigger_deprecation;

/// `DeprecateJsonStreamerValueTransformerTagPass`.
#[derive(Debug, Clone, Default)]
pub struct DeprecateJsonStreamerValueTransformerTagPass;

impl DeprecateJsonStreamerValueTransformerTagPass {
    /// `DeprecateJsonStreamerValueTransformerTagPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\DeprecateJsonStreamerValueTransformerTagPass";

    /// `new DeprecateJsonStreamerValueTransformerTagPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for DeprecateJsonStreamerValueTransformerTagPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("json_streamer.stream_writer") {
            return Ok(());
        }

        let ids: Vec<String> = container
            .find_tagged_service_ids("json_streamer.value_transformer", true)?
            .keys()
            .map(str::to_string)
            .collect();
        for id in ids {
            let definition = container.get_definition(&id)?;
            if definition.has_tag("json_streamer.property_value_transformer") {
                continue;
            }

            trigger_deprecation(
                b"symfony/json-streamer",
                b"8.1",
                format!(
                    "The \"json_streamer.value_transformer\" tag is deprecated, use \"json_streamer.property_value_transformer\" instead on service \"{id}\"."
                )
                .as_bytes(),
            );
            definition.add_tag("json_streamer.property_value_transformer", PhpArray::new());
        }
        Ok(())
    }
}
