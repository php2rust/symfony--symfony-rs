//! Port of `MailerBundle.php`: the mailer, its transports and listeners.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer MailerBundle.php

mod mailer_config;
mod mailer_debug_config;
mod mailer_transports_config;
mod mailer_webhook_config;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::tree::invalid_argument;
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, config, import};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, ErrorKind, InvalidBehavior, Reference, Result,
};
use symfony_mime::dependency_injection::mailer_objects::HEADERS;

use crate::dependency_injection::{
    IN_MEMORY_PGP_PUBLIC_KEY_REPOSITORY, IN_MEMORY_SMIME_CERTIFICATE_REPOSITORY,
    RemoveMissingDependenciesPass,
};
use crate::header::TrackingHeader;

/// `MailerBundle::class`.
pub const MAILER_BUNDLE: &str = "Symfony\\Component\\Mailer\\MailerBundle";

const CONSOLE_BUNDLE: &str = "Symfony\\Component\\Console\\ConsoleBundle";
const MESSENGER_BUNDLE: &str = "Symfony\\Component\\Messenger\\MessengerBundle";
const CONSOLE_APPLICATION: &str = "Symfony\\Component\\Console\\Application";
const LIMITER_INTERFACE: &str = "Symfony\\Component\\RateLimiter\\LimiterInterface";
const PROCESS: &str = "Symfony\\Component\\Process\\Process";
const WEBHOOK_CONTROLLER: &str = "Symfony\\Component\\Webhook\\Controller\\WebhookController";
const REQUEST_PARSER_INTERFACE: &str =
    "Symfony\\Component\\Webhook\\Client\\RequestParserInterface";

/// `getOpensslCiphers()`: the values of the `OPENSSL_CIPHER_*` constants by
/// their unprefixed name. PHP's `openssl` extension is taken as loaded.
const OPENSSL_CIPHERS: [(&str, i64); 8] = [
    ("RC2_40", 0),
    ("RC2_128", 1),
    ("RC2_64", 2),
    ("DES", 3),
    ("3DES", 4),
    ("AES_128_CBC", 5),
    ("AES_192_CBC", 6),
    ("AES_256_CBC", 7),
];

/// `$classToServices`: the transport factories by class, with their
/// package and service.
const CLASS_TO_SERVICES: [(&str, &str, &str); 25] = [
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
        "Symfony\\Component\\Mailer\\Bridge\\Cloudflare\\Transport\\CloudflareTransportFactory",
        "symfony/cloudflare-mailer",
        "mailer.transport_factory.cloudflare",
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
        "Symfony\\Component\\Mailer\\Bridge\\MailKite\\Transport\\MailKiteTransportFactory",
        "symfony/mail-kite-mailer",
        "mailer.transport_factory.mailkite",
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
        "Symfony\\Component\\Mailer\\Bridge\\PufferPost\\Transport\\PufferPostTransportFactory",
        "symfony/puffer-post-mailer",
        "mailer.transport_factory.pufferpost",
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
    (
        "Symfony\\Component\\Mailer\\Bridge\\TurboSmtp\\Transport\\TurboSmtpTransportFactory",
        "symfony/turbo-smtp-mailer",
        "mailer.transport_factory.turbosmtp",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\ZohoCpaas\\Transport\\ZohoCpaasTransportFactory",
        "symfony/zoho-cpaas-mailer",
        "mailer.transport_factory.zohocpaas",
    ),
];

/// `$webhookRequestParsers`: the request parsers by class, with their
/// package and service.
const WEBHOOK_REQUEST_PARSERS: [(&str, &str, &str); 15] = [
    (
        "Symfony\\Component\\Mailer\\Bridge\\AhaSend\\Webhook\\AhaSendRequestParser",
        "symfony/aha-send-mailer",
        "mailer.webhook.request_parser.ahasend",
    ),
    (
        "Symfony\\Component\\Mailer\\Bridge\\Azure\\Webhook\\AzureRequestParser",
        "symfony/azure-mailer",
        "mailer.webhook.request_parser.azure",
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
        "Symfony\\Component\\Mailer\\Bridge\\Scaleway\\Webhook\\ScalewayRequestParser",
        "symfony/scaleway-mailer",
        "mailer.webhook.request_parser.scaleway",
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
    (
        "Symfony\\Component\\Mailer\\Bridge\\TurboSmtp\\Webhook\\TurboSmtpRequestParser",
        "symfony/turbo-smtp-mailer",
        "mailer.webhook.request_parser.turbosmtp",
    ),
];

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/mailer",
    class_file: "MailerBundle.php",
    configs: &[
        ("Resources/config/mailer.php", mailer_config::configure),
        (
            "Resources/config/mailer_transports.php",
            mailer_transports_config::configure,
        ),
        (
            "Resources/config/mailer_debug.php",
            mailer_debug_config::configure,
        ),
        (
            "Resources/config/mailer_webhook.php",
            mailer_webhook_config::configure,
        ),
    ],
};

/// `class MailerBundle extends AbstractBundle`: the subclass's methods;
/// [`MailerBundle::bundle`] is `new MailerBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MailerBundle;

impl MailerBundle {
    /// `new MailerBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(MAILER_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(CONSOLE_BUNDLE, true),
            RequiredBundle::new(MESSENGER_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for MailerBundle {
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    .can_be_disabled(None)?
    .validate()
    .if_true_with(|v| isset(v, "dsn") && get(v, "transports").is_truthy())
    .then_invalid("\"dsn\" and \"transports\" cannot be used together.")
    .end()?
    .children()
    .scalar_node("message_bus")?
    .resolves_at_compile_time(true)
    .default_null()?
    .info("The message bus to use. Defaults to the default bus if the Messenger component is installed.")
    .end()
    .scalar_node("dsn")?
    .default_null()?
    .end()
    .array_node("transports", Some("transport"))?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .before_normalization()
    .if_string()
    .then(|v| Ok(Value::Array(php_array!["dsn" => v])))
    .end()?
    .children()
    .scalar_node("dsn")?
    .end()
    .scalar_node("rate_limiter")?
    .resolves_at_compile_time(true)
    .default_null()?
    .info("Rate limiter name used to limit the number of messages sent through this transport; when the limit is exceeded, sending fails with a RateLimitExceededException.")
    .end()
    .end()
    .end()
    .end()
    .array_node("envelope", None)?
    .info("Mailer Envelope configuration")
    .children()
    .scalar_node("sender")?
    .end()
    .array_node("recipients", Some("recipient"))?
    .perform_no_deep_merging()
    .accept_and_wrap(&[ExprType::String], None)?
    .before_normalization()
    .if_array()
    .then(truthy_values)
    .end()?
    .prototype("scalar")?
    .end()
    .end()
    .array_node("allowed_recipients", Some("allowed_recipient"))?
    .info("A list of regular expressions that allow recipients when \"recipients\" option is defined.")
    .example(php_array![".*@example\\.com"])?
    .perform_no_deep_merging()
    .accept_and_wrap(&[ExprType::String], None)?
    .before_normalization()
    .if_array()
    .then(truthy_values)
    .end()?
    .prototype("scalar")?
    .end()
    .end()
    .end()
    .end()
    .array_node("headers", Some("header"))?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .normalize_keys(false)
    .treat_null_like(Value::Null)
    .treat_true_like(true)
    .accept_and_wrap(&[ExprType::String, ExprType::Array], Some(b"value"))?
    .before_normalization()
    .if_array()
    .then(|v| {
            let only_value = v.as_array().is_some_and(|a| a.keys().eq([&Key::from("value")]));
            Ok(if only_value { v } else { Value::Array(php_array!["value" => v]) })
        })
    .end()?
    .children()
    .variable_node("value")?
    .end()
    .end()
    .end()
    .end()
    .array_node("tracking", None)?
    .info("Default open/click tracking for every message that does not carry an explicit \"X-Track\" header; null keeps each provider's default. An \"X-Track\" entry in the \"headers\" option wins over this one.")
    .add_defaults_if_not_set()
    .children()
    .enum_node("opens")?
    .values(vec![true.into(), false.into(), Value::Null])?
    .default_null()?
    .end()
    .enum_node("clicks")?
    .values(vec![true.into(), false.into(), Value::Null])?
    .default_null()?
    .end()
    .end()
    .end()
    .array_node("dkim_signer", None)?
    .add_defaults_if_not_set()
    .can_be_enabled(None)?
    .info("DKIM signer configuration")
    .children()
    .scalar_node("key")?
    .info("Key content, or path to key (in PEM format with the `file://` prefix)")
    .default_value(Value::from(""))?
    .cannot_be_empty()?
    .end()
    .scalar_node("domain")?
    .default_value(Value::from(""))?
    .end()
    .scalar_node("select")?
    .default_value(Value::from(""))?
    .end()
    .scalar_node("passphrase")?
    .info("The private key passphrase")
    .default_value(Value::from(""))?
    .end()
    .array_node("options", Some("option"))?
    .perform_no_deep_merging()
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .prototype("variable")?
    .end()
    .end()
    .end()
    .end()
    .array_node("smime_signer", None)?
    .add_defaults_if_not_set()
    .can_be_enabled(None)?
    .info("S/MIME signer configuration")
    .children()
    .scalar_node("key")?
    .info("Path to key (in PEM format)")
    .default_value(Value::from(""))?
    .cannot_be_empty()?
    .end()
    .scalar_node("certificate")?
    .info("Path to certificate (in PEM format without the `file://` prefix)")
    .default_value(Value::from(""))?
    .cannot_be_empty()?
    .end()
    .scalar_node("passphrase")?
    .info("The private key passphrase")
    .default_null()?
    .end()
    .scalar_node("extra_certificates")?
    .default_null()?
    .end()
    .integer_node("sign_options")?
    .default_null()?
    .end()
    .end()
    .end()
    .array_node("smime_encrypter", None)?
    .add_defaults_if_not_set()
    .can_be_enabled(None)?
    .info("S/MIME encrypter configuration")
    .validate()
    .if_true_with(|v| get(v, "enabled").is_truthy() && is_empty_string(get(v, "repository")) && !get(v, "certificates").is_truthy())
    .then_invalid("You must configure either \"smime_encrypter.repository\" or \"smime_encrypter.certificates\".")
    .end()?
    .validate()
    .if_true_with(|v| !is_empty_string(get(v, "repository")) && get(v, "certificates").is_truthy())
    .then_invalid("You cannot use both \"smime_encrypter.repository\" and \"smime_encrypter.certificates\" at the same time.")
    .end()?
    .children()
    .scalar_node("repository")?
    .resolves_at_compile_time(true)
    .info("S/MIME certificate repository service. This service shall implement the `Symfony\\Component\\Mailer\\EventListener\\SmimeCertificateRepositoryInterface`.")
    .default_value(Value::from(""))?
    .end()
    .array_node("certificates", None)?
    .info("Recipient S/MIME certificates, as a map of email address to certificate file path. Cannot be used together with \"repository\".")
    .normalize_keys(false)
    .use_attribute_as_key("email", true)
    .scalar_prototype()?
    .end()
    .end()
    .enum_node("on_missing_certificate")?
    .info("Default behavior when a recipient has no S/MIME certificate: \"send_unencrypted\" (send the message unencrypted, deprecated since 8.2), \"fail\" (throw an exception), \"encrypt\" (encrypt for the recipients that have a certificate, the others receive an unreadable message), \"skip\" (encrypt for the recipients that have a certificate and drop the others from the envelope; note that \"mailer.envelope.recipients\" is applied afterwards and overrides that list). Can be overridden per message by setting the \"X-SMime-Encrypt\" header to one of these values.")
    .values(vec!["send_unencrypted".into(), "fail".into(), "encrypt".into(), "skip".into()])?
    .default_value(Value::from("send_unencrypted"))?
    .end()
    .boolean_node("encrypt_for_sender")?
    .info("Also encrypt for the sender, when a certificate is available for its address, so that the sender can read the messages it sent.")
    .default_false()?
    .end()
    .integer_node("cipher")?
    .info("A set of algorithms used to encrypt the message")
    .default_null()?
    .before_normalization()
    .if_string()
    .then(openssl_cipher)
    .end()?
    .validate()
    .if_true_with(|v| !v.is_null() && !OPENSSL_CIPHERS.iter().any(|(_, value)| matches!(v, Value::Int(v) if v == value)))
    .then_invalid("You must provide a valid cipher.")
    .end()?
    .end()
    .end()
    .end()
    .array_node("pgp_signer", None)?
    .add_defaults_if_not_set()
    .can_be_enabled(None)?
    .info("PGP/MIME signer configuration")
    .validate()
    .if_true_with(|v| get(v, "enabled").is_truthy() && is_empty_string(get(v, "secret_key")))
    .then_invalid("You must configure \"pgp_signer.secret_key\".")
    .end()?
    .children()
    .scalar_node("secret_key")?
    .info("Path to the secret key (ASCII armored format without the `file://` prefix)")
    .default_value(Value::from(""))?
    .end()
    .scalar_node("public_key")?
    .info("Path to the public key (ASCII armored format without the `file://` prefix)")
    .default_null()?
    .end()
    .scalar_node("passphrase")?
    .info("The secret key passphrase")
    .default_null()?
    .end()
    .scalar_node("binary")?
    .info("Path to the GnuPG binary")
    .default_value(Value::from("gpg"))?
    .end()
    .enum_node("digest_algorithm")?
    .info("The digest algorithm used to sign the message")
    .values(vec!["SHA224".into(), "SHA256".into(), "SHA384".into(), "SHA512".into()])?
    .default_value(Value::from("SHA512"))?
    .end()
    .end()
    .end()
    .array_node("pgp_encrypter", None)?
    .add_defaults_if_not_set()
    .can_be_enabled(None)?
    .info("PGP/MIME encrypter configuration")
    .validate()
    .if_true_with(|v| get(v, "enabled").is_truthy() && is_empty_string(get(v, "repository")) && !get(v, "keys").is_truthy())
    .then_invalid("You must configure either \"pgp_encrypter.repository\" or \"pgp_encrypter.keys\".")
    .end()?
    .validate()
    .if_true_with(|v| !is_empty_string(get(v, "repository")) && get(v, "keys").is_truthy())
    .then_invalid("You cannot use both \"pgp_encrypter.repository\" and \"pgp_encrypter.keys\" at the same time.")
    .end()?
    .children()
    .scalar_node("repository")?
    .resolves_at_compile_time(true)
    .info("Service or class implementing `Symfony\\Component\\Mailer\\EventListener\\PgpPublicKeyRepositoryInterface` to provide recipient PGP public keys.")
    .default_value(Value::from(""))?
    .end()
    .array_node("keys", None)?
    .info("Recipient PGP public keys, as a map of email address to the path of a file holding exactly one key with a user ID for that address. Cannot be used together with \"repository\".")
    .normalize_keys(false)
    .use_attribute_as_key("email", true)
    .scalar_prototype()?
    .end()
    .end()
    .scalar_node("binary")?
    .info("Path to the GnuPG binary")
    .default_value(Value::from("gpg"))?
    .end()
    .enum_node("cipher_algorithm")?
    .info("The cipher algorithm used to encrypt the message")
    .values(vec!["AES".into(), "AES192".into(), "AES256".into(), "TWOFISH".into(), "CAMELLIA128".into(), "CAMELLIA192".into(), "CAMELLIA256".into()])?
    .default_value(Value::from("AES256"))?
    .end()
    .float_node("timeout")?
    .info("Timeout in seconds for the GPG process (null for no timeout)")
    .default_value(Value::from(60.0))?
    .end()
    .boolean_node("hide_recipients")?
    .info("Hide every recipient's key ID in the encrypted message (gpg --hidden-recipient-file). Recipients listed in the Bcc header are always hidden regardless of this option; set it to true to also hide To and Cc recipients.")
    .default_false()?
    .end()
    .enum_node("on_missing_key")?
    .info("Default behavior when a recipient has no PGP public key: \"fail\" (throw an exception), \"encrypt\" (encrypt for the recipients that have a key, the others receive an unreadable message), \"skip\" (encrypt for the recipients that have a key and drop the others from the envelope; note that \"mailer.envelope.recipients\" is applied afterwards and overrides that list). The message is never sent unencrypted. Can be overridden per message by setting the \"X-Pgp-Encrypt\" header to one of these values.")
    .values(vec!["fail".into(), "encrypt".into(), "skip".into()])?
    .default_value(Value::from("fail"))?
    .end()
    .boolean_node("encrypt_for_sender")?
    .info("Also encrypt for the sender, when a public key is available for its address, so that the sender can read the messages it sent.")
    .default_false()?
    .end()
    .end()
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for MailerBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        import(configurator, "Resources/config/mailer.php")?;
        import(configurator, "Resources/config/mailer_transports.php")?;
        import(configurator, "Resources/config/mailer_debug.php")?;

        let has_webhook = {
            let mut container = lock(container);
            let container = &mut *container;
            if !Classes(container.class_registry()).class_exists(CONSOLE_APPLICATION) {
                container.remove_definition("console.command.mailer_test");
            }
            load_transports(container, config)?;
            load_listeners(container, config)?;
            load_signers(container, config)?;
            load_encrypters(container, config)?;
            Classes(container.class_registry()).class_exists(WEBHOOK_CONTROLLER)
        };

        if has_webhook {
            import(configurator, "Resources/config/mailer_webhook.php")?;
            load_webhook(&mut lock(container))?;
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for MailerBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(RemoveMissingDependenciesPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}

/// `$array[$key]`, `null` when it is not there.
fn get<'a>(value: &'a Value, key: &str) -> &'a Value {
    config::at(value, key)
}

/// `isset($array[$key])`.
fn isset(value: &Value, key: &str) -> bool {
    !get(value, key).is_null()
}

/// `'' === $value`.
fn is_empty_string(value: &Value) -> bool {
    matches!(value, Value::String(s) if s.as_bytes().is_empty())
}

/// `array_values(array_filter($v))`.
#[expect(clippy::unnecessary_wraps, reason = "a normalization closure")]
fn truthy_values(v: Value) -> std::result::Result<Value, ConfigError> {
    let Value::Array(items) = v else {
        return Ok(v);
    };
    Ok(Value::Array(PhpArray::list(
        items.values().filter(|i| i.is_truthy()).cloned(),
    )))
}

/// The value of the cipher that `$v` names.
#[expect(clippy::needless_pass_by_value, reason = "a normalization closure")]
fn openssl_cipher(v: Value) -> std::result::Result<Value, ConfigError> {
    let name = config::string(&v);
    OPENSSL_CIPHERS
        .iter()
        .find(|(cipher, _)| *cipher == name)
        .map(|(_, value)| Value::Int(*value))
        .ok_or_else(|| invalid_argument(format!("\"{name}\" is not a valid OPENSSL cipher.")))
}

/// `new LogicException($message)` of the container component.
fn logic(message: &str) -> Error {
    Error::new(ErrorKind::Logic, message)
}

/// The transports, their rate limiters, the message bus and the factories
/// of the bridges.
fn load_transports(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    let transports = config::array(config, "transports");
    let dsn = if transports.is_empty() && config::get(config, "dsn").is_null() {
        Value::from("smtp://null")
    } else {
        config::get(config, "dsn").clone()
    };
    let transports = if dsn.is_truthy() {
        php_array!["main" => php_array!["dsn" => dsn]]
    } else {
        transports
    };

    let mut dsns = PhpArray::new();
    for (name, transport) in transports.iter() {
        // array_column() skips a transport without a DSN, which array_combine() refuses
        let Some(dsn) = transport.as_array().and_then(|t| t.get(&Key::from("dsn"))) else {
            return Err(Error::new(
                ErrorKind::Other("ValueError".to_owned()),
                "array_combine(): Argument #1 ($keys) and argument #2 ($values) must have the same number of elements",
            ));
        };
        dsns.insert(name.clone(), dsn.clone());
    }
    container
        .get_definition("mailer.transports")?
        .set_argument(0, dsns);

    let mut rate_limiters = PhpArray::new();
    for (name, transport) in transports.iter() {
        let rate_limiter = get(transport, "rate_limiter");
        if !rate_limiter.is_truthy() {
            continue;
        }
        if !Classes(container.class_registry()).interface_exists(LIMITER_INTERFACE) {
            return Err(logic(
                "Rate limiter cannot be used within Mailer as the RateLimiter component is not installed. Try running \"composer require symfony/rate-limiter\".",
            ));
        }
        let reference = Reference::new(format!("limiter.{}", config::string(rate_limiter)));
        rate_limiters.insert(name.clone(), Value::from(reference));
    }

    if rate_limiters.is_empty() {
        container.remove_definition("mailer.rate_limiter_locator");
    } else {
        container
            .get_definition("mailer.rate_limiter_locator")?
            .replace_argument(0, rate_limiters)?;
    }

    let message_bus = config::get(config, "message_bus");
    let bus = if matches!(message_bus, Value::Bool(false)) {
        Value::Null
    } else if message_bus.is_truthy() {
        Value::from(Reference::new(config::string(message_bus)))
    } else {
        Value::from(Reference::with_behavior(
            "messenger.default_bus",
            InvalidBehavior::Null,
        ))
    };
    container
        .get_definition("mailer.mailer")?
        .replace_argument(1, bus)?;

    for (class, package, service) in CLASS_TO_SERVICES {
        if !container.will_be_available(package, class, &["symfony/mailer"]) {
            container.remove_definition(service);
        }
    }
    Ok(())
}

/// The envelope and the message listeners.
fn load_listeners(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    let envelope = config::get(config, "envelope");
    let envelope_listener = container.get_definition("mailer.envelope_listener")?;
    envelope_listener.set_argument(0, get(envelope, "sender").clone());
    envelope_listener.set_argument(1, get(envelope, "recipients").clone());
    let allowed = get(envelope, "allowed_recipients")
        .as_array()
        .cloned()
        .unwrap_or_default();
    envelope_listener.set_argument(2, allowed);

    let tracking = config::get(config, "tracking");
    let has_tracking = isset(tracking, "opens") || isset(tracking, "clicks");
    let config_headers = config::array(config, "headers");

    if config_headers.is_empty() && !has_tracking {
        container.remove_definition("mailer.message_listener");
        return Ok(());
    }

    let headers = Definition::new(Some(HEADERS), PhpArray::new());
    let has_header = config_headers
        .keys()
        .any(|name| name.bytes().eq_ignore_ascii_case(b"x-track"));
    if has_tracking && !has_header {
        let header = Definition::new(
            Some(TrackingHeader::CLASS),
            php_array![
                get(tracking, "opens").clone(),
                get(tracking, "clicks").clone()
            ],
        );
        headers.add_method_call("add", php_array![header], false)?;
    }
    for (name, data) in config_headers.iter() {
        headers.add_method_call(
            "addHeader",
            php_array![name.to_value(), get(data, "value").clone()],
            false,
        )?;
    }
    container
        .get_definition("mailer.message_listener")?
        .set_argument(0, headers);
    Ok(())
}

/// Sets the arguments of `definition` to the options `names`, in their
/// order.
fn set_arguments(definition: &Definition, options: &Value, names: &[&str]) {
    for (i, name) in (0_i64..).zip(names) {
        definition.set_argument(i, get(options, name).clone());
    }
}

/// The DKIM, S/MIME and PGP/MIME signers.
fn load_signers(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    let signer = config::get(config, "dkim_signer");
    if get(signer, "enabled").is_truthy() {
        set_arguments(
            &container.get_definition("mailer.dkim_signer")?,
            signer,
            &["key", "domain", "select", "options", "passphrase"],
        );
    } else {
        container.remove_definition("mailer.dkim_signer");
        container.remove_definition("mailer.dkim_signer.listener");
    }

    let signer = config::get(config, "smime_signer");
    if get(signer, "enabled").is_truthy() {
        set_arguments(
            &container.get_definition("mailer.smime_signer")?,
            signer,
            &[
                "certificate",
                "key",
                "passphrase",
                "extra_certificates",
                "sign_options",
            ],
        );
    } else {
        container.remove_definition("mailer.smime_signer");
        container.remove_definition("mailer.smime_signer.listener");
    }

    let signer = config::get(config, "pgp_signer");
    if get(signer, "enabled").is_truthy() {
        if !Classes(container.class_registry()).class_exists(PROCESS) {
            return Err(logic(
                "PGP/MIME signed messages support cannot be enabled as the Process component is not installed. Try running \"composer require symfony/process\".",
            ));
        }
        let definition = container.get_definition("mailer.pgp_signer")?;
        set_arguments(
            &definition,
            signer,
            &["secret_key", "public_key", "passphrase"],
        );
        definition.set_argument(
            3,
            php_array![
                "binary" => get(signer, "binary").clone(),
                "digest_algorithm" => get(signer, "digest_algorithm").clone(),
            ],
        );
    } else {
        container.remove_definition("mailer.pgp_signer");
        container.remove_definition("mailer.pgp_signer.listener");
    }
    Ok(())
}

/// Defines the repository `id`: one in memory of the class `class` for the
/// `files` option, or the configured service.
fn load_repository(
    container: &mut ContainerBuilder,
    id: &str,
    class: &str,
    options: &Value,
    files: &str,
) -> Result<()> {
    let files = get(options, files);
    if files.is_truthy() {
        container.set_definition(id, Definition::new(Some(class), php_array![files.clone()]))?;
    } else {
        container.set_alias(id, config::string(get(options, "repository")))?;
    }
    Ok(())
}

/// The S/MIME and PGP/MIME encrypters.
fn load_encrypters(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    let encrypter = config::get(config, "smime_encrypter");
    if get(encrypter, "enabled").is_truthy() {
        load_repository(
            container,
            "mailer.smime_encrypter.repository",
            IN_MEMORY_SMIME_CERTIFICATE_REPOSITORY,
            encrypter,
            "certificates",
        )?;
        container.set_parameter(
            "mailer.smime_encrypter.cipher",
            get(encrypter, "cipher").clone(),
        )?;
        let listener = container.get_definition("mailer.smime_encrypter.listener")?;
        listener.set_argument(2, get(encrypter, "on_missing_certificate").clone());
        listener.set_argument(3, get(encrypter, "encrypt_for_sender").clone());
    } else {
        container.remove_definition("mailer.smime_encrypter.listener");
    }

    let encrypter = config::get(config, "pgp_encrypter");
    if get(encrypter, "enabled").is_truthy() {
        if !Classes(container.class_registry()).class_exists(PROCESS) {
            return Err(logic(
                "PGP/MIME encrypted messages support cannot be enabled as the Process component is not installed. Try running \"composer require symfony/process\".",
            ));
        }
        load_repository(
            container,
            "mailer.pgp_encrypter.repository",
            IN_MEMORY_PGP_PUBLIC_KEY_REPOSITORY,
            encrypter,
            "keys",
        )?;
        container
            .get_definition("mailer.pgp_encrypter")?
            .set_argument(
                0,
                php_array![
                    "binary" => get(encrypter, "binary").clone(),
                    "cipher_algorithm" => get(encrypter, "cipher_algorithm").clone(),
                    "timeout" => get(encrypter, "timeout").clone(),
                    "hide_recipients" => get(encrypter, "hide_recipients").clone(),
                ],
            );
        let listener = container.get_definition("mailer.pgp_encrypter.listener")?;
        listener.set_argument(2, get(encrypter, "on_missing_key").clone());
        listener.set_argument(3, get(encrypter, "encrypt_for_sender").clone());
    } else {
        container.remove_definition("mailer.pgp_encrypter");
        container.remove_definition("mailer.pgp_encrypter.listener");
    }
    Ok(())
}

/// The webhook request parsers of the bridges.
fn load_webhook(container: &mut ContainerBuilder) -> Result<()> {
    let debug = container.get_parameter("kernel.debug")?.is_truthy();

    for (class, package, service) in WEBHOOK_REQUEST_PARSERS {
        let name = service.rsplit('.').next().unwrap_or_default();
        let target = format!("mailer.{name}");
        container.get_alias(class)?.set_deprecated(
            "symfony/mailer",
            "8.2",
            &format!("The \"%alias_id%\" alias is deprecated, use #[Target('{target}')] with \"{REQUEST_PARSER_INTERFACE}\" instead."),
        )?;

        if !container.will_be_available(package, class, &["symfony/mailer"]) {
            container.remove_definition(service);
            continue;
        }

        container.register_alias_for_argument(
            service,
            REQUEST_PARSER_INTERFACE,
            Some(&format!("{target}.request_parser")),
            Some(&target),
        )?;

        let provider_ips = debug
            .then(|| Classes(container.class_registry()).constant(class, "PROVIDER_IPS"))
            .flatten();
        if let Some(ips) = provider_ips {
            let ips = ips
                .as_array()
                .map_or_default(|ips| ips.values().cloned().collect::<Vec<_>>());
            let ips = PhpArray::list(ips.into_iter().chain([Value::from("127.0.0.1")]));
            container
                .get_definition(service)?
                .set_argument("$allowedIPs", ips);
        }
    }
    Ok(())
}
