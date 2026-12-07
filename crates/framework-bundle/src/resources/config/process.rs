//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\process.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/process.php

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("process.messenger.process_message_handler"),
            Some("Symfony\\Component\\Process\\Messenger\\RunProcessMessageHandler"),
        )?
        .tag("messenger.message_handler", php_array!["sign" => true])?;

    Ok(())
}
