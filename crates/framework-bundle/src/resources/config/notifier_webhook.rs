//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\notifier_webhook.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/notifier_webhook.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("notifier.webhook.request_parser.lox24"),
        Some("Symfony\\Component\\Notifier\\Bridge\\Lox24\\Webhook\\Lox24RequestParser"),
    )?;
    services.alias(
        "Symfony\\Component\\Notifier\\Bridge\\Lox24\\Webhook\\Lox24RequestParser",
        "notifier.webhook.request_parser.lox24",
    )?;
    services.set(
        Some("notifier.webhook.request_parser.smsbox"),
        Some("Symfony\\Component\\Notifier\\Bridge\\Smsbox\\Webhook\\SmsboxRequestParser"),
    )?;
    services.alias(
        "Symfony\\Component\\Notifier\\Bridge\\Smsbox\\Webhook\\SmsboxRequestParser",
        "notifier.webhook.request_parser.smsbox",
    )?;
    services.set(
        Some("notifier.webhook.request_parser.sweego"),
        Some("Symfony\\Component\\Notifier\\Bridge\\Sweego\\Webhook\\SweegoRequestParser"),
    )?;
    services.alias(
        "Symfony\\Component\\Notifier\\Bridge\\Sweego\\Webhook\\SweegoRequestParser",
        "notifier.webhook.request_parser.sweego",
    )?;
    services.set(
        Some("notifier.webhook.request_parser.twilio"),
        Some("Symfony\\Component\\Notifier\\Bridge\\Twilio\\Webhook\\TwilioRequestParser"),
    )?;
    services.alias(
        "Symfony\\Component\\Notifier\\Bridge\\Twilio\\Webhook\\TwilioRequestParser",
        "notifier.webhook.request_parser.twilio",
    )?;
    services.set(
        Some("notifier.webhook.request_parser.vonage"),
        Some("Symfony\\Component\\Notifier\\Bridge\\Vonage\\Webhook\\VonageRequestParser"),
    )?;
    services.alias(
        "Symfony\\Component\\Notifier\\Bridge\\Vonage\\Webhook\\VonageRequestParser",
        "notifier.webhook.request_parser.vonage",
    )?;

    Ok(())
}
