//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\ssi.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/ssi.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("ssi"),
        Some("Symfony\\Component\\HttpKernel\\HttpCache\\Ssi"),
    )?;
    services
        .set(
            Some("ssi_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\SurrogateListener"),
        )?
        .args(php_array![service("ssi").ignore_on_invalid()])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    Ok(())
}
