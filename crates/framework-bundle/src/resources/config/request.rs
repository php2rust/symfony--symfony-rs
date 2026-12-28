//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\request.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/request.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, abstract_arg};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("request.add_request_formats_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\AddRequestFormatsListener"),
        )?
        .args(php_array![abstract_arg("formats")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    Ok(())
}
