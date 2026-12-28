//! The service definitions of `Resources/config/process.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process Resources/config/process.php

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;

const RUN_PROCESS_MESSAGE_HANDLER: &str =
    "Symfony\\Component\\Process\\Messenger\\RunProcessMessageHandler";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(crate) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("process.messenger.process_message_handler"),
            Some(RUN_PROCESS_MESSAGE_HANDLER),
        )?
        .tag("messenger.message_handler", php_array!["sign" => true])?;

    Ok(())
}
