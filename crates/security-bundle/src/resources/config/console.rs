//! Port of Symfony\Bundle\SecurityBundle\Resources\config\console.php: the
//! service definitions `SecurityExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/console.php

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
            Some("security.command.user_password_hash"),
            Some("Symfony\\Component\\PasswordHasher\\Command\\UserPasswordHashCommand"),
        )?
        .args(php_array![
            service("security.password_hasher_factory"),
            abstract_arg("list of user classes")
        ])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
