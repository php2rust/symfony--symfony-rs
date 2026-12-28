//! Port of `DependencyInjection\RemoveUuid47TransformerPass`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid DependencyInjection/RemoveUuid47TransformerPass.php

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::services::UUID47_TRANSFORMER;

/// Removes the `uuid47_transformer` service when no secret is configured:
/// neither the `uuid47_secret` option nor the `kernel.secret` parameter.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveUuid47TransformerPass;

impl CompilerPassInterface for RemoveUuid47TransformerPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Uid\\DependencyInjection\\RemoveUuid47TransformerPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("uuid47_transformer")
            || container.has_parameter("kernel.secret")
        {
            return Ok(());
        }

        let secret = container
            .get_definition("uuid47_transformer")?
            .argument(0)?;
        if !secret.identical(&Value::from("%kernel.secret%")) {
            return Ok(());
        }

        container.remove_definition("uuid47_transformer");
        container.remove_alias(UUID47_TRANSFORMER);
        Ok(())
    }
}
