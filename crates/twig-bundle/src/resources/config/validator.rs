//! Port of Symfony\Bundle\TwigBundle\Resources\config\validator.php: the service
//! definitions `TwigExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Resources/config/validator.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("twig.validator"),
            Some("Symfony\\Bridge\\Twig\\Validator\\Constraints\\TwigValidator"),
        )?
        .args(php_array![service("twig")])?
        .tag("validator.constraint_validator", PhpArray::new())?;

    Ok(())
}
