//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\web_link.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/web_link.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("web_link.http_header_serializer"),
        Some("Symfony\\Component\\WebLink\\HttpHeaderSerializer"),
    )?;
    services.alias(
        "Symfony\\Component\\WebLink\\HttpHeaderSerializer",
        "web_link.http_header_serializer",
    )?;
    services.set(
        Some("web_link.http_header_parser"),
        Some("Symfony\\Component\\WebLink\\HttpHeaderParser"),
    )?;
    services.alias(
        "Symfony\\Component\\WebLink\\HttpHeaderParser",
        "web_link.http_header_parser",
    )?;
    services
        .set(
            Some("web_link.add_link_header_listener"),
            Some("Symfony\\Component\\WebLink\\EventListener\\AddLinkHeaderListener"),
        )?
        .args(php_array![service("web_link.http_header_serializer")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    Ok(())
}
