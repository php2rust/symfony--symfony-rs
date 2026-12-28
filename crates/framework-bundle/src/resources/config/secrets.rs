//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\secrets.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/secrets.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("secrets.vault"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Secrets\\SodiumVault"),
        )?
        .args(php_array![
            abstract_arg("Secret dir, set in FrameworkExtension"),
            service("secrets.decryption_key").ignore_on_invalid(),
            abstract_arg("Secret env var, set in FrameworkExtension"),
        ])?;
    services
        .set(
            Some("secrets.env_var_loader"),
            Some("Symfony\\Component\\DependencyInjection\\StaticEnvVarLoader"),
        )?
        .args(php_array![service("secrets.vault")])?
        .tag("container.env_var_loader", PhpArray::new())?;
    services
        .set(Some("secrets.decryption_key"), None)?
        .parent("container.env")?
        .args(php_array![abstract_arg(
            "Decryption env var, set in FrameworkExtension"
        ),])?;
    services
        .set(
            Some("secrets.local_vault"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Secrets\\DotenvVault"),
        )?
        .args(php_array![abstract_arg(
            ".env file path, set in FrameworkExtension"
        ),])?;

    Ok(())
}
