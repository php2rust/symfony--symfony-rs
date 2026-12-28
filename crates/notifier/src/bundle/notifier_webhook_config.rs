//! The service definitions of `Resources/config/notifier_webhook.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Resources/config/notifier_webhook.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const LOX24_REQUEST_PARSER: &str =
    "Symfony\\Component\\Notifier\\Bridge\\Lox24\\Webhook\\Lox24RequestParser";
const SMSBOX_REQUEST_PARSER: &str =
    "Symfony\\Component\\Notifier\\Bridge\\Smsbox\\Webhook\\SmsboxRequestParser";
const SWEEGO_REQUEST_PARSER: &str =
    "Symfony\\Component\\Notifier\\Bridge\\Sweego\\Webhook\\SweegoRequestParser";
const TWILIO_REQUEST_PARSER: &str =
    "Symfony\\Component\\Notifier\\Bridge\\Twilio\\Webhook\\TwilioRequestParser";
const VONAGE_REQUEST_PARSER: &str =
    "Symfony\\Component\\Notifier\\Bridge\\Vonage\\Webhook\\VonageRequestParser";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("notifier.webhook.request_parser.lox24"),
        Some(LOX24_REQUEST_PARSER),
    )?;
    services.alias(
        LOX24_REQUEST_PARSER,
        "notifier.webhook.request_parser.lox24",
    )?;
    services.set(
        Some("notifier.webhook.request_parser.smsbox"),
        Some(SMSBOX_REQUEST_PARSER),
    )?;
    services.alias(
        SMSBOX_REQUEST_PARSER,
        "notifier.webhook.request_parser.smsbox",
    )?;
    services
        .set(
            Some("notifier.webhook.request_parser.sweego"),
            Some(SWEEGO_REQUEST_PARSER),
        )?
        .args(php_array![service("clock").null_on_invalid()])?;
    services.alias(
        SWEEGO_REQUEST_PARSER,
        "notifier.webhook.request_parser.sweego",
    )?;
    services.set(
        Some("notifier.webhook.request_parser.twilio"),
        Some(TWILIO_REQUEST_PARSER),
    )?;
    services.alias(
        TWILIO_REQUEST_PARSER,
        "notifier.webhook.request_parser.twilio",
    )?;
    services
        .set(
            Some("notifier.webhook.request_parser.vonage"),
            Some(VONAGE_REQUEST_PARSER),
        )?
        .args(php_array![service("clock").null_on_invalid()])?;
    services.alias(
        VONAGE_REQUEST_PARSER,
        "notifier.webhook.request_parser.vonage",
    )?;

    Ok(())
}
