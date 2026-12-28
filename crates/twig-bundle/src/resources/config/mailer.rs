//! Port of Symfony\Bundle\TwigBundle\Resources\config\mailer.php: the service
//! definitions `TwigExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Resources/config/mailer.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("twig.mailer.message_listener"),
            Some("Symfony\\Component\\Mailer\\EventListener\\MessageListener"),
        )?
        .args(php_array![Value::Null, service("twig.mime_body_renderer")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("twig.mime_body_renderer"),
            Some("Symfony\\Bridge\\Twig\\Mime\\BodyRenderer"),
        )?
        .args(php_array![service("twig")])?;
    services.alias(
        "Symfony\\Component\\Mime\\BodyRendererInterface",
        "twig.mime_body_renderer",
    )?;

    Ok(())
}
