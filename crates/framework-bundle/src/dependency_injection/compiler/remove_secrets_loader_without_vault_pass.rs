//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\RemoveSecretsLoaderWithoutVaultPass.php:
//! removes the env var loader of the secrets vault when the directory of
//! the vault does not exist in the project. This spares building the vault
//! when looking up env vars that are not defined.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/RemoveSecretsLoaderWithoutVaultPass.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use symfony_config::resource::FileExistenceResource;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::{ContainerBuilder, Error, Result};
use symfony_filesystem::Path;

use crate::secrets::SodiumVault;

/// `RemoveSecretsLoaderWithoutVaultPass`.
#[derive(Debug, Clone, Default)]
pub struct RemoveSecretsLoaderWithoutVaultPass;

impl RemoveSecretsLoaderWithoutVaultPass {
    /// `RemoveSecretsLoaderWithoutVaultPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\RemoveSecretsLoaderWithoutVaultPass";

    /// `new RemoveSecretsLoaderWithoutVaultPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RemoveSecretsLoaderWithoutVaultPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("secrets.env_var_loader")
            || !container.has_definition("secrets.vault")
        {
            return Ok(());
        }

        let vault = container.get_definition("secrets.vault")?;

        if vault.class().as_deref() != Some(SodiumVault::CLASS) {
            return Ok(());
        }

        if container.get_definitions().values().any(|definition| {
            definition
                .decorated_service()
                .is_some_and(|decorated| decorated.id == "secrets.vault")
        }) {
            return Ok(());
        }

        let dir = vault
            .arguments()
            .get(&Key::Int(0))
            .cloned()
            .unwrap_or_default();
        let dir = container.get_parameter_bag().resolve_value(&dir, &[])?;

        if !matches!(dir, Value::String(_)) {
            return Ok(());
        }

        let dir =
            container.resolve_env_placeholders(dir, &EnvFormat::Sprintf("\0".to_owned()), None)?;
        let dir = container.get_parameter_bag().unescape_value(&dir);
        let mut dir = dir
            .to_php_string()
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec());

        if let Some(i) = dir.iter().position(|b| *b == 0) {
            // The path depends on env vars, like the runtime environment by default: check the directory that holds every vault
            dir.truncate(i);
            dir.push(b'.');
            dir = php2rs_compatibility_tools::value::path::dirname(&dir);
        }

        // A vault outside of the project can be a mount that exists only at runtime
        if !container.has_parameter("kernel.project_dir") {
            return Ok(());
        }
        let bag = container.get_parameter_bag();
        let project_dir =
            bag.unescape_value(&bag.resolve_value(&Value::from("%kernel.project_dir%"), &[])?);
        let project_dir = project_dir
            .to_php_string()
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec());
        if !Path::is_base_path(&project_dir, &dir).map_err(|error| {
            Error::invalid_argument(String::from_utf8_lossy(error.message()).into_owned())
        })? {
            return Ok(());
        }

        if php2rs_compatibility_tools::value::path::to_path(&dir).is_some_and(|dir| dir.is_dir()) {
            return Ok(());
        }

        container.add_resource(Arc::new(FileExistenceResource::new(&dir)));
        container.remove_definition("secrets.env_var_loader");
        Ok(())
    }
}
