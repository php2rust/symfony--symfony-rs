//! The service definitions of `Resources/config/web_link.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link Resources/config/web_link.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const ADD_LINK_HEADER_LISTENER: &str =
    "Symfony\\Component\\WebLink\\EventListener\\AddLinkHeaderListener";
const HTTP_HEADER_PARSER: &str = "Symfony\\Component\\WebLink\\HttpHeaderParser";
const HTTP_HEADER_SERIALIZER: &str = "Symfony\\Component\\WebLink\\HttpHeaderSerializer";
const JSON_LINKSET_PARSER: &str = "Symfony\\Component\\WebLink\\JsonLinksetParser";
const JSON_LINKSET_SERIALIZER: &str = "Symfony\\Component\\WebLink\\JsonLinksetSerializer";
const LINK_TEMPLATE_HEADER_PARSER: &str = "Symfony\\Component\\WebLink\\LinkTemplateHeaderParser";
const LINK_TEMPLATE_HEADER_SERIALIZER: &str =
    "Symfony\\Component\\WebLink\\LinkTemplateHeaderSerializer";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("web_link.http_header_serializer"),
        Some(HTTP_HEADER_SERIALIZER),
    )?;
    services.alias(HTTP_HEADER_SERIALIZER, "web_link.http_header_serializer")?;
    services.set(
        Some("web_link.http_header_parser"),
        Some(HTTP_HEADER_PARSER),
    )?;
    services.alias(HTTP_HEADER_PARSER, "web_link.http_header_parser")?;
    services.set(
        Some("web_link.link_template_header_serializer"),
        Some(LINK_TEMPLATE_HEADER_SERIALIZER),
    )?;
    services.alias(
        LINK_TEMPLATE_HEADER_SERIALIZER,
        "web_link.link_template_header_serializer",
    )?;
    services.set(
        Some("web_link.link_template_header_parser"),
        Some(LINK_TEMPLATE_HEADER_PARSER),
    )?;
    services.alias(
        LINK_TEMPLATE_HEADER_PARSER,
        "web_link.link_template_header_parser",
    )?;
    services.set(
        Some("web_link.json_linkset_serializer"),
        Some(JSON_LINKSET_SERIALIZER),
    )?;
    services.alias(JSON_LINKSET_SERIALIZER, "web_link.json_linkset_serializer")?;
    services.set(
        Some("web_link.json_linkset_parser"),
        Some(JSON_LINKSET_PARSER),
    )?;
    services.alias(JSON_LINKSET_PARSER, "web_link.json_linkset_parser")?;
    services
        .set(
            Some("web_link.add_link_header_listener"),
            Some(ADD_LINK_HEADER_LISTENER),
        )?
        .args(php_array![
            service("web_link.http_header_serializer"),
            service("web_link.link_template_header_serializer")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    Ok(())
}
