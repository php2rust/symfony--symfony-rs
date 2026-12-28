//! Port of DependencyInjection/RemoveMissingDependenciesPass.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper DependencyInjection/RemoveMissingDependenciesPass.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::definition::DefinitionError;
use symfony_dependency_injection::{ContainerBuilder, Result};

const HTTP_CLIENT_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface";

/// `class RemoveMissingDependenciesPass implements CompilerPassInterface`
/// (`@internal`): makes the asset mapper's HTTP client an error when the
/// application has none.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveMissingDependenciesPass;

impl RemoveMissingDependenciesPass {
    /// `RemoveMissingDependenciesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\AssetMapper\\DependencyInjection\\RemoveMissingDependenciesPass";
}

impl CompilerPassInterface for RemoveMissingDependenciesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("asset_mapper") {
            return Ok(());
        }

        if !container.has("http_client") {
            container
                .register("asset_mapper.http_client", Some(HTTP_CLIENT_INTERFACE))?
                .add_tag("container.error", PhpArray::new())
                .add_error(DefinitionError::Text(
                    "You cannot use the AssetMapper integration since the HttpClient component is not enabled. Try enabling the \"framework.http_client\" config option.".to_owned(),
                ));
        }
        Ok(())
    }
}
