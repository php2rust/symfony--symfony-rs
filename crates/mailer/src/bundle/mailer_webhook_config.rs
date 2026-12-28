//! The service definitions of `Resources/config/mailer_webhook.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Resources/config/mailer_webhook.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const AHA_SEND_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\AhaSend\\RemoteEvent\\AhaSendPayloadConverter";
const AHA_SEND_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\AhaSend\\Webhook\\AhaSendRequestParser";
const AZURE_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Azure\\RemoteEvent\\AzurePayloadConverter";
const AZURE_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Azure\\Webhook\\AzureRequestParser";
const BREVO_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Brevo\\RemoteEvent\\BrevoPayloadConverter";
const BREVO_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Brevo\\Webhook\\BrevoRequestParser";
const MAILCHIMP_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\RemoteEvent\\MailchimpPayloadConverter";
const MAILCHIMP_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\Webhook\\MailchimpRequestParser";
const MAILER_SEND_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\MailerSend\\RemoteEvent\\MailerSendPayloadConverter";
const MAILER_SEND_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\MailerSend\\Webhook\\MailerSendRequestParser";
const MAILGUN_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\RemoteEvent\\MailgunPayloadConverter";
const MAILGUN_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Webhook\\MailgunRequestParser";
const MAILJET_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailjet\\RemoteEvent\\MailjetPayloadConverter";
const MAILJET_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailjet\\Webhook\\MailjetRequestParser";
const MAILOMAT_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailomat\\RemoteEvent\\MailomatPayloadConverter";
const MAILOMAT_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailomat\\Webhook\\MailomatRequestParser";
const MAILTRAP_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\RemoteEvent\\MailtrapPayloadConverter";
const MAILTRAP_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\Webhook\\MailtrapRequestParser";
const POSTMARK_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Postmark\\RemoteEvent\\PostmarkPayloadConverter";
const POSTMARK_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Postmark\\Webhook\\PostmarkRequestParser";
const RESEND_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Resend\\RemoteEvent\\ResendPayloadConverter";
const RESEND_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Resend\\Webhook\\ResendRequestParser";
const SCALEWAY_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Scaleway\\RemoteEvent\\ScalewayPayloadConverter";
const SCALEWAY_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Scaleway\\Webhook\\ScalewayRequestParser";
const SENDGRID_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Sendgrid\\RemoteEvent\\SendgridPayloadConverter";
const SENDGRID_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Sendgrid\\Webhook\\SendgridRequestParser";
const SWEEGO_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Sweego\\RemoteEvent\\SweegoPayloadConverter";
const SWEEGO_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Sweego\\Webhook\\SweegoRequestParser";
const TURBO_SMTP_PAYLOAD_CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\TurboSmtp\\RemoteEvent\\TurboSmtpPayloadConverter";
const TURBO_SMTP_REQUEST_PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\TurboSmtp\\Webhook\\TurboSmtpRequestParser";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("mailer.payload_converter.azure"),
        Some(AZURE_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.azure"),
            Some(AZURE_REQUEST_PARSER),
        )?
        .args(php_array![service("mailer.payload_converter.azure")])?;
    services.alias(AZURE_REQUEST_PARSER, "mailer.webhook.request_parser.azure")?;
    services.set(
        Some("mailer.payload_converter.brevo"),
        Some(BREVO_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.brevo"),
            Some(BREVO_REQUEST_PARSER),
        )?
        .args(php_array![service("mailer.payload_converter.brevo")])?;
    services.alias(BREVO_REQUEST_PARSER, "mailer.webhook.request_parser.brevo")?;
    services.set(
        Some("mailer.payload_converter.mailersend"),
        Some(MAILER_SEND_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.mailersend"),
            Some(MAILER_SEND_REQUEST_PARSER),
        )?
        .args(php_array![service("mailer.payload_converter.mailersend")])?;
    services.alias(
        MAILER_SEND_REQUEST_PARSER,
        "mailer.webhook.request_parser.mailersend",
    )?;
    services.set(
        Some("mailer.payload_converter.mailgun"),
        Some(MAILGUN_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.mailgun"),
            Some(MAILGUN_REQUEST_PARSER),
        )?
        .args(php_array![
            service("mailer.payload_converter.mailgun"),
            service("clock").null_on_invalid()
        ])?;
    services.alias(
        MAILGUN_REQUEST_PARSER,
        "mailer.webhook.request_parser.mailgun",
    )?;
    services.set(
        Some("mailer.payload_converter.mailjet"),
        Some(MAILJET_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.mailjet"),
            Some(MAILJET_REQUEST_PARSER),
        )?
        .args(php_array![service("mailer.payload_converter.mailjet")])?;
    services.alias(
        MAILJET_REQUEST_PARSER,
        "mailer.webhook.request_parser.mailjet",
    )?;
    services.set(
        Some("mailer.payload_converter.mailomat"),
        Some(MAILOMAT_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.mailomat"),
            Some(MAILOMAT_REQUEST_PARSER),
        )?
        .args(php_array![
            service("mailer.payload_converter.mailomat"),
            43200,
            service("clock").null_on_invalid()
        ])?;
    services.alias(
        MAILOMAT_REQUEST_PARSER,
        "mailer.webhook.request_parser.mailomat",
    )?;
    services.set(
        Some("mailer.payload_converter.postmark"),
        Some(POSTMARK_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.postmark"),
            Some(POSTMARK_REQUEST_PARSER),
        )?
        .args(php_array![service("mailer.payload_converter.postmark")])?;
    services.alias(
        POSTMARK_REQUEST_PARSER,
        "mailer.webhook.request_parser.postmark",
    )?;
    services.set(
        Some("mailer.payload_converter.mailtrap"),
        Some(MAILTRAP_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.mailtrap"),
            Some(MAILTRAP_REQUEST_PARSER),
        )?
        .args(php_array![service("mailer.payload_converter.mailtrap")])?;
    services.alias(
        MAILTRAP_REQUEST_PARSER,
        "mailer.webhook.request_parser.mailtrap",
    )?;
    services.set(
        Some("mailer.payload_converter.resend"),
        Some(RESEND_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.resend"),
            Some(RESEND_REQUEST_PARSER),
        )?
        .args(php_array![
            service("mailer.payload_converter.resend"),
            service("clock").null_on_invalid()
        ])?;
    services.alias(
        RESEND_REQUEST_PARSER,
        "mailer.webhook.request_parser.resend",
    )?;
    services.set(
        Some("mailer.payload_converter.scaleway"),
        Some(SCALEWAY_PAYLOAD_CONVERTER),
    )?;
    services.set(Some("mailer.webhook.request_parser.scaleway"), Some(SCALEWAY_REQUEST_PARSER))?.args(php_array![0 => service("mailer.payload_converter.scaleway"), 1 => service("http_client").null_on_invalid(), 2 => service("cache.mailer.webhook").null_on_invalid(), "$clock" => service("clock").null_on_invalid()])?;
    services.alias(
        SCALEWAY_REQUEST_PARSER,
        "mailer.webhook.request_parser.scaleway",
    )?;
    services
        .set(Some("cache.mailer.webhook"), None)?
        .parent("cache.app")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag("kernel.test_state", php_array!["method" => "clear"])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.app"],
        )?;
    services.set(
        Some("mailer.payload_converter.sendgrid"),
        Some(SENDGRID_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.sendgrid"),
            Some(SENDGRID_REQUEST_PARSER),
        )?
        .args(php_array![
            service("mailer.payload_converter.sendgrid"),
            service("clock").null_on_invalid()
        ])?;
    services.alias(
        SENDGRID_REQUEST_PARSER,
        "mailer.webhook.request_parser.sendgrid",
    )?;
    services.set(
        Some("mailer.payload_converter.sweego"),
        Some(SWEEGO_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.sweego"),
            Some(SWEEGO_REQUEST_PARSER),
        )?
        .args(php_array![
            service("mailer.payload_converter.sweego"),
            service("clock").null_on_invalid()
        ])?;
    services.alias(
        SWEEGO_REQUEST_PARSER,
        "mailer.webhook.request_parser.sweego",
    )?;
    services.set(
        Some("mailer.payload_converter.ahasend"),
        Some(AHA_SEND_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.ahasend"),
            Some(AHA_SEND_REQUEST_PARSER),
        )?
        .args(php_array![
            service("mailer.payload_converter.ahasend"),
            service("clock").null_on_invalid()
        ])?;
    services.alias(
        AHA_SEND_REQUEST_PARSER,
        "mailer.webhook.request_parser.ahasend",
    )?;
    services.set(
        Some("mailer.payload_converter.mailchimp"),
        Some(MAILCHIMP_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.mailchimp"),
            Some(MAILCHIMP_REQUEST_PARSER),
        )?
        .args(php_array![service("mailer.payload_converter.mailchimp")])?;
    services.alias(
        MAILCHIMP_REQUEST_PARSER,
        "mailer.webhook.request_parser.mailchimp",
    )?;
    services.set(
        Some("mailer.payload_converter.turbosmtp"),
        Some(TURBO_SMTP_PAYLOAD_CONVERTER),
    )?;
    services
        .set(
            Some("mailer.webhook.request_parser.turbosmtp"),
            Some(TURBO_SMTP_REQUEST_PARSER),
        )?
        .args(php_array![service("mailer.payload_converter.turbosmtp")])?;
    services.alias(
        TURBO_SMTP_REQUEST_PARSER,
        "mailer.webhook.request_parser.turbosmtp",
    )?;

    Ok(())
}
