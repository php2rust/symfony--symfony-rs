//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerMailerConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::{Definition, Error, InvalidBehavior, Reference, Result};

use super::Ctx;
use super::http::key_string;
use super::php::{array, at, get, string, truthy};

const MAILER: &str = "Symfony\\Component\\Mailer\\Mailer";
const HEADERS: &str = "Symfony\\Component\\Mime\\Header\\Headers";

/// `$classToServices`: each bridge's transport factory and its service.
const TRANSPORT_FACTORIES: &[(&str, &str, &str)] = &[
    (
        "Symfony\\Component\\Mailer\\Bridge\\AhaSend\\Transport\\AhaSendTransportFactory",
        "symfony/aha-send-mailer",
        "mailer.transport_factory.ahasend",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Azure\\Transport\\AzureTransportFactory",
        "symfony/azure-mailer",
        "mailer.transport_factory.azure",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Brevo\\Transport\\BrevoTransportFactory",
        "symfony/brevo-mailer",
        "mailer.transport_factory.brevo",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Google\\Transport\\GmailTransportFactory",
        "symfony/google-mailer",
        "mailer.transport_factory.gmail",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Infobip\\Transport\\InfobipTransportFactory",
        "symfony/infobip-mailer",
        "mailer.transport_factory.infobip",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\MailerSend\\Transport\\MailerSendTransportFactory",
        "symfony/mailer-send-mailer",
        "mailer.transport_factory.mailersend",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Transport\\MailgunTransportFactory",
        "symfony/mailgun-mailer",
        "mailer.transport_factory.mailgun",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Mailjet\\Transport\\MailjetTransportFactory",
        "symfony/mailjet-mailer",
        "mailer.transport_factory.mailjet",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Mailomat\\Transport\\MailomatTransportFactory",
        "symfony/mailomat-mailer",
        "mailer.transport_factory.mailomat",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\MailPace\\Transport\\MailPaceTransportFactory",
        "symfony/mail-pace-mailer",
        "mailer.transport_factory.mailpace",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\Transport\\MandrillTransportFactory",
        "symfony/mailchimp-mailer",
        "mailer.transport_factory.mailchimp",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\MicrosoftGraph\\Transport\\MicrosoftGraphTransportFactory",
        "symfony/microsoft-graph-mailer",
        "mailer.transport_factory.microsoftgraph",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Postal\\Transport\\PostalTransportFactory",
        "symfony/postal-mailer",
        "mailer.transport_factory.postal",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Postmark\\Transport\\PostmarkTransportFactory",
        "symfony/postmark-mailer",
        "mailer.transport_factory.postmark",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\Transport\\MailtrapTransportFactory",
        "symfony/mailtrap-mailer",
        "mailer.transport_factory.mailtrap",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Resend\\Transport\\ResendTransportFactory",
        "symfony/resend-mailer",
        "mailer.transport_factory.resend",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Scaleway\\Transport\\ScalewayTransportFactory",
        "symfony/scaleway-mailer",
        "mailer.transport_factory.scaleway",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Sendgrid\\Transport\\SendgridTransportFactory",
        "symfony/sendgrid-mailer",
        "mailer.transport_factory.sendgrid",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Amazon\\Transport\\SesTransportFactory",
        "symfony/amazon-mailer",
        "mailer.transport_factory.amazon",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Sweego\\Transport\\SweegoTransportFactory",
        "symfony/sweego-mailer",
        "mailer.transport_factory.sweego",
    ),
];

/// `$webhookRequestParsers`: each bridge's webhook request parser and its service.
const WEBHOOK_REQUEST_PARSERS: &[(&str, &str, &str)] = &[
    (
        "Symfony\\Component\\Mailer\\Bridge\\AhaSend\\Webhook\\AhaSendRequestParser",
        "symfony/aha-send-mailer",
        "mailer.webhook.request_parser.ahasend",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Brevo\\Webhook\\BrevoRequestParser",
        "symfony/brevo-mailer",
        "mailer.webhook.request_parser.brevo",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\MailerSend\\Webhook\\MailerSendRequestParser",
        "symfony/mailer-send-mailer",
        "mailer.webhook.request_parser.mailersend",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\Webhook\\MailchimpRequestParser",
        "symfony/mailchimp-mailer",
        "mailer.webhook.request_parser.mailchimp",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Webhook\\MailgunRequestParser",
        "symfony/mailgun-mailer",
        "mailer.webhook.request_parser.mailgun",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Mailjet\\Webhook\\MailjetRequestParser",
        "symfony/mailjet-mailer",
        "mailer.webhook.request_parser.mailjet",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Mailomat\\Webhook\\MailomatRequestParser",
        "symfony/mailomat-mailer",
        "mailer.webhook.request_parser.mailomat",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Postmark\\Webhook\\PostmarkRequestParser",
        "symfony/postmark-mailer",
        "mailer.webhook.request_parser.postmark",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\Webhook\\MailtrapRequestParser",
        "symfony/mailtrap-mailer",
        "mailer.webhook.request_parser.mailtrap",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Resend\\Webhook\\ResendRequestParser",
        "symfony/resend-mailer",
        "mailer.webhook.request_parser.resend",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Sendgrid\\Webhook\\SendgridRequestParser",
        "symfony/sendgrid-mailer",
        "mailer.webhook.request_parser.sendgrid",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Sweego\\Webhook\\SweegoRequestParser",
        "symfony/sweego-mailer",
        "mailer.webhook.request_parser.sweego",
    ),
];

/// `(array) $value`.
fn array_cast(value: &Value) -> Value {
    match value {
        Value::Array(_) => value.clone(),
        Value::Null => Value::Array(PhpArray::new()),
        other => Value::Array(PhpArray::list([other.clone()])),
    }
}

/// `registerMailerConfiguration($config, $container, $loader, $webhookEnabled)`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
pub(super) fn register_mailer_configuration(
    config: &PhpArray,
    ctx: &Ctx,
    webhook_enabled: bool,
) -> Result<()> {
    if !ctx.classes.class_exists(MAILER) {
        return Err(Error::logic(
            "Mailer support cannot be enabled as the component is not installed. Try running \"composer require symfony/mailer\".",
        ));
    }

    ctx.load("mailer.php")?;
    ctx.load("mailer_transports.php")?;
    let mut config = config.clone();
    if !truthy(&config, "transports") && get(&config, "dsn").is_null() {
        config.insert("dsn", Value::from("smtp://null"));
    }
    let transports = if truthy(&config, "dsn") {
        Value::Array(php_array!["main" => get(&config, "dsn").clone()])
    } else {
        get(&config, "transports").clone()
    };
    let mut c = ctx.c();
    c.get_definition("mailer.transports")?
        .set_argument(0, transports);

    let mailer = c.get_definition("mailer.mailer")?;
    let message_bus = get(&config, "message_bus");
    if message_bus.identical(&Value::Bool(false)) {
        mailer.replace_argument(1, Value::Null)?;
    } else {
        mailer.replace_argument(
            1,
            if message_bus.is_truthy() {
                Reference::new(string(message_bus))
            } else {
                Reference::with_behavior("messenger.default_bus", InvalidBehavior::Null)
            },
        )?;
    }

    for (class, package, service) in TRANSPORT_FACTORIES {
        if !ctx.classes.will_be_available(
            package,
            class,
            &["symfony/framework-bundle", "symfony/mailer"],
        ) {
            c.remove_definition(service);
        }
    }

    let envelope = get(&config, "envelope");
    let or = |value: &Value, default: Value| {
        if value.is_null() {
            default
        } else {
            value.clone()
        }
    };
    c.get_definition("mailer.envelope_listener")?
        .set_argument(0, at(envelope, "sender").clone())
        .set_argument(1, at(envelope, "recipients").clone())
        .set_argument(
            2,
            or(
                at(envelope, "allowed_recipients"),
                Value::Array(PhpArray::new()),
            ),
        );

    if truthy(&config, "headers") {
        let headers = Definition::new(Some(HEADERS), PhpArray::new());
        for (name, data) in array(&config, "headers").iter() {
            let name = key_string(name);
            let mut value = at(data, "value").clone();
            if ["from", "to", "cc", "bcc", "reply-to"].contains(&name.to_ascii_lowercase().as_str())
            {
                value = array_cast(&value);
            }
            headers.add_method_call("addHeader", php_array![name.as_str(), value], false)?;
        }
        c.get_definition("mailer.message_listener")?
            .set_argument(0, headers);
    } else {
        c.remove_definition("mailer.message_listener");
    }

    let dkim_signer = array(&config, "dkim_signer");
    if truthy(&dkim_signer, "enabled") {
        c.get_definition("mailer.dkim_signer")?
            .set_argument(0, get(&dkim_signer, "key").clone())
            .set_argument(1, get(&dkim_signer, "domain").clone())
            .set_argument(2, get(&dkim_signer, "select").clone())
            .set_argument(3, get(&dkim_signer, "options").clone())
            .set_argument(4, get(&dkim_signer, "passphrase").clone());
    } else {
        c.remove_definition("mailer.dkim_signer");
        c.remove_definition("mailer.dkim_signer.listener");
    }

    let smime_signer = array(&config, "smime_signer");
    if truthy(&smime_signer, "enabled") {
        c.get_definition("mailer.smime_signer")?
            .set_argument(0, get(&smime_signer, "certificate").clone())
            .set_argument(1, get(&smime_signer, "key").clone())
            .set_argument(2, get(&smime_signer, "passphrase").clone())
            .set_argument(3, get(&smime_signer, "extra_certificates").clone())
            .set_argument(4, get(&smime_signer, "sign_options").clone());
    } else {
        c.remove_definition("mailer.smime_signer");
        c.remove_definition("mailer.smime_signer.listener");
    }

    let smime_encrypter = array(&config, "smime_encrypter");
    if truthy(&smime_encrypter, "enabled") {
        c.set_alias(
            "mailer.smime_encrypter.repository",
            string(get(&smime_encrypter, "repository")).as_str(),
        )?;
        c.set_parameter(
            "mailer.smime_encrypter.cipher",
            get(&smime_encrypter, "cipher").clone(),
        )?;
    } else {
        c.remove_definition("mailer.smime_encrypter.listener");
    }
    drop(c);

    if webhook_enabled {
        ctx.load("mailer_webhook.php")?;

        let mut c = ctx.c();
        let debug = c.get_parameter("kernel.debug")?.is_truthy();
        for (class, package, service) in WEBHOOK_REQUEST_PARSERS {
            if !ctx.classes.will_be_available(
                package,
                class,
                &["symfony/framework-bundle", "symfony/mailer"],
            ) {
                c.remove_definition(service);
            } else if debug && let Some(provider_ips) = ctx.classes.constant(class, "PROVIDER_IPS")
            {
                // [...$class::PROVIDER_IPS, '127.0.0.1']
                let mut ips = PhpArray::new();
                for ip in provider_ips
                    .as_array()
                    .map(PhpArray::values)
                    .into_iter()
                    .flatten()
                {
                    let _ = ips.push(ip.clone());
                }
                let _ = ips.push(Value::from("127.0.0.1"));
                c.get_definition(service)?
                    .set_argument("$allowedIPs", Value::Array(ips));
            }
        }
    }
    Ok(())
}
