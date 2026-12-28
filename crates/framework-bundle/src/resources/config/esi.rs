//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\esi.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/esi.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("esi"),
        Some("Symfony\\Component\\HttpKernel\\HttpCache\\Esi"),
    )?;
    services
        .set(
            Some("esi_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\SurrogateListener"),
        )?
        .args(php_array![service("esi").ignore_on_invalid()])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    Ok(())
}
