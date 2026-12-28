//! The service definitions of `Resources/config/mime_type.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Resources/config/mime_type.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const MIME_TYPES: &str = "Symfony\\Component\\Mime\\MimeTypes";
const MIME_TYPES_INTERFACE: &str = "Symfony\\Component\\Mime\\MimeTypesInterface";
const MIME_TYPE_GUESSER_INTERFACE: &str = "Symfony\\Component\\Mime\\MimeTypeGuesserInterface";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(Some("mime_types"), Some(MIME_TYPES))?.call(
        "setDefault",
        php_array![service("mime_types")],
        false,
    )?;
    services.alias(MIME_TYPES_INTERFACE, "mime_types")?;
    services.alias(MIME_TYPE_GUESSER_INTERFACE, "mime_types")?;

    Ok(())
}
