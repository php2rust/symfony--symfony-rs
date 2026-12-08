//! Port of Symfony\Bundle\TwigBundle\Resources\config\importmap.php: the service
//! definitions `TwigExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Resources/config/importmap.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("twig.runtime.importmap"),
            Some("Symfony\\Bridge\\Twig\\Extension\\ImportMapRuntime"),
        )?
        .args(php_array![service("asset_mapper.importmap.renderer")])?
        .tag("twig.runtime", PhpArray::new())?;
    services
        .set(
            Some("twig.extension.importmap"),
            Some("Symfony\\Bridge\\Twig\\Extension\\ImportMapExtension"),
        )?
        .tag("twig.extension", PhpArray::new())?;

    Ok(())
}
