//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\remote_event.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/remote_event.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, tagged_locator};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("remote_event.messenger.handler"),
            Some("Symfony\\Component\\RemoteEvent\\Messenger\\ConsumeRemoteEventHandler"),
        )?
        .args(php_array![tagged_locator(
            "remote_event.consumer",
            Some("consumer"),
            PhpArray::new(),
            true
        ),])?
        .tag("messenger.message_handler", PhpArray::new())?;

    Ok(())
}
