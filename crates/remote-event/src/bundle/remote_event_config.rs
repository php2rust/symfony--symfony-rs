//! The service definitions of `Resources/config/remote_event.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/remote-event Resources/config/remote_event.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, tagged_locator};

const CONSUME_REMOTE_EVENT_HANDLER: &str =
    "Symfony\\Component\\RemoteEvent\\Messenger\\ConsumeRemoteEventHandler";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("remote_event.messenger.handler"),
            Some(CONSUME_REMOTE_EVENT_HANDLER),
        )?
        .args(php_array![tagged_locator(
            "remote_event.consumer",
            Some("consumer"),
            PhpArray::new(),
            true
        )])?
        .tag("messenger.message_handler", PhpArray::new())?;

    Ok(())
}
