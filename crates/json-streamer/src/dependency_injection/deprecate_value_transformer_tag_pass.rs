//! Port of symfony/json-streamer DependencyInjection/DeprecateValueTransformerTagPass.php:
//! services tagged with the deprecated `json_streamer.value_transformer`
//! also get `json_streamer.property_value_transformer`, with a
//! deprecation.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer DependencyInjection/DeprecateValueTransformerTagPass.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_deprecation_contracts::trigger_deprecation;

/// `DeprecateValueTransformerTagPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DeprecateValueTransformerTagPass;

impl DeprecateValueTransformerTagPass {
    /// `DeprecateValueTransformerTagPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\JsonStreamer\\DependencyInjection\\DeprecateValueTransformerTagPass";

    /// `new DeprecateValueTransformerTagPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for DeprecateValueTransformerTagPass {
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
