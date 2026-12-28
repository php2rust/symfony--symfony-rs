//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\fragment_listener.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/fragment_listener.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, param, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("fragment.listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\FragmentListener"),
        )?
        .args(php_array![service("uri_signer"), param("fragment.path")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    Ok(())
}
