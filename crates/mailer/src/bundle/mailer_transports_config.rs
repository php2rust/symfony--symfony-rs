//! The service definitions of `Resources/config/mailer_transports.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Resources/config/mailer_transports.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const ABSTRACT_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Mailer\\Transport\\AbstractTransportFactory";

/// `$factories`.
const FACTORIES: [(&str, &str); 29] = [
    (
        "ahasend",
        "Symfony\\Component\\Mailer\\Bridge\\AhaSend\\Transport\\AhaSendTransportFactory",
    ),
    (
        "amazon",
        "Symfony\\Component\\Mailer\\Bridge\\Amazon\\Transport\\SesTransportFactory",
    ),
    (
        "azure",
        "Symfony\\Component\\Mailer\\Bridge\\Azure\\Transport\\AzureTransportFactory",
    ),
    (
        "brevo",
        "Symfony\\Component\\Mailer\\Bridge\\Brevo\\Transport\\BrevoTransportFactory",
    ),
    (
        "cloudflare",
        "Symfony\\Component\\Mailer\\Bridge\\Cloudflare\\Transport\\CloudflareTransportFactory",
    ),
    (
        "gmail",
        "Symfony\\Component\\Mailer\\Bridge\\Google\\Transport\\GmailTransportFactory",
    ),
    (
        "infobip",
        "Symfony\\Component\\Mailer\\Bridge\\Infobip\\Transport\\InfobipTransportFactory",
    ),
    (
        "mailchimp",
        "Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\Transport\\MandrillTransportFactory",
    ),
    (
        "mailersend",
        "Symfony\\Component\\Mailer\\Bridge\\MailerSend\\Transport\\MailerSendTransportFactory",
    ),
    (
        "mailgun",
        "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Transport\\MailgunTransportFactory",
    ),
    (
        "mailjet",
        "Symfony\\Component\\Mailer\\Bridge\\Mailjet\\Transport\\MailjetTransportFactory",
    ),
    (
        "mailkite",
        "Symfony\\Component\\Mailer\\Bridge\\MailKite\\Transport\\MailKiteTransportFactory",
    ),
    (
        "mailomat",
        "Symfony\\Component\\Mailer\\Bridge\\Mailomat\\Transport\\MailomatTransportFactory",
    ),
    (
        "mailpace",
        "Symfony\\Component\\Mailer\\Bridge\\MailPace\\Transport\\MailPaceTransportFactory",
    ),
    (
        "microsoftgraph",
        "Symfony\\Component\\Mailer\\Bridge\\MicrosoftGraph\\Transport\\MicrosoftGraphTransportFactory",
    ),
    (
        "native",
        "Symfony\\Component\\Mailer\\Transport\\NativeTransportFactory",
    ),
    (
        "null",
        "Symfony\\Component\\Mailer\\Transport\\NullTransportFactory",
    ),
    (
        "postal",
        "Symfony\\Component\\Mailer\\Bridge\\Postal\\Transport\\PostalTransportFactory",
    ),
    (
        "postmark",
        "Symfony\\Component\\Mailer\\Bridge\\Postmark\\Transport\\PostmarkTransportFactory",
    ),
    (
        "pufferpost",
        "Symfony\\Component\\Mailer\\Bridge\\PufferPost\\Transport\\PufferPostTransportFactory",
    ),
    (
        "mailtrap",
        "Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\Transport\\MailtrapTransportFactory",
    ),
    (
        "resend",
        "Symfony\\Component\\Mailer\\Bridge\\Resend\\Transport\\ResendTransportFactory",
    ),
    (
        "scaleway",
        "Symfony\\Component\\Mailer\\Bridge\\Scaleway\\Transport\\ScalewayTransportFactory",
    ),
    (
        "sendgrid",
        "Symfony\\Component\\Mailer\\Bridge\\Sendgrid\\Transport\\SendgridTransportFactory",
    ),
    (
        "sendmail",
        "Symfony\\Component\\Mailer\\Transport\\SendmailTransportFactory",
    ),
    (
        "smtp",
        "Symfony\\Component\\Mailer\\Transport\\Smtp\\EsmtpTransportFactory",
    ),
    (
        "sweego",
        "Symfony\\Component\\Mailer\\Bridge\\Sweego\\Transport\\SweegoTransportFactory",
    ),
    (
        "turbosmtp",
        "Symfony\\Component\\Mailer\\Bridge\\TurboSmtp\\Transport\\TurboSmtpTransportFactory",
    ),
    (
        "zohocpaas",
        "Symfony\\Component\\Mailer\\Bridge\\ZohoCpaas\\Transport\\ZohoCpaasTransportFactory",
    ),
];

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("mailer.transport_factory.abstract"),
            Some(ABSTRACT_TRANSPORT_FACTORY),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("event_dispatcher"),
            service("http_client").ignore_on_invalid(),
            service("logger").ignore_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "mailer"])?;
    for (name, class) in FACTORIES {
        container
            .services()?
            .set(
                Some(&format!("mailer.transport_factory.{name}")),
                Some(class),
            )?
            .parent("mailer.transport_factory.abstract")?
            .tag("mailer.transport_factory", PhpArray::new())?;
    }

    Ok(())
}
