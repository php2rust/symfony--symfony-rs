//! The service definitions of `Resources/config/mailer.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Resources/config/mailer.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, closure, param, service, tagged_iterator,
};

const DKIM_SIGNED_MESSAGE_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\DkimSignedMessageListener";
const DKIM_SIGNER: &str = "Symfony\\Component\\Mime\\Crypto\\DkimSigner";
const ENVELOPE_LISTENER: &str = "Symfony\\Component\\Mailer\\EventListener\\EnvelopeListener";
const MAILER: &str = "Symfony\\Component\\Mailer\\Mailer";
const MAILER_INTERFACE: &str = "Symfony\\Component\\Mailer\\MailerInterface";
const MAILER_TEST_COMMAND: &str = "Symfony\\Component\\Mailer\\Command\\MailerTestCommand";
const MESSAGE_HANDLER: &str = "Symfony\\Component\\Mailer\\Messenger\\MessageHandler";
const MESSAGE_LISTENER: &str = "Symfony\\Component\\Mailer\\EventListener\\MessageListener";
const MESSAGE_LOGGER_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\MessageLoggerListener";
const MESSENGER_TRANSPORT_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\MessengerTransportListener";
const PGP_ENCRYPTER: &str = "Symfony\\Component\\Mime\\Crypto\\PgpEncrypter";
const PGP_MIME_ENCRYPTED_MESSAGE_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\PgpMimeEncryptedMessageListener";
const PGP_MIME_SIGNED_MESSAGE_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\PgpMimeSignedMessageListener";
const PGP_SIGNER: &str = "Symfony\\Component\\Mime\\Crypto\\PgpSigner";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const SMIME_ENCRYPTED_MESSAGE_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\SmimeEncryptedMessageListener";
const SMIME_SIGNED_MESSAGE_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\SmimeSignedMessageListener";
const S_MIME_SIGNER: &str = "Symfony\\Component\\Mime\\Crypto\\SMimeSigner";
const TRANSPORT: &str = "Symfony\\Component\\Mailer\\Transport";
const TRANSPORTS: &str = "Symfony\\Component\\Mailer\\Transport\\Transports";
const TRANSPORT_INTERFACE: &str = "Symfony\\Component\\Mailer\\Transport\\TransportInterface";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("mailer.mailer"), Some(MAILER))?
        .args(php_array![
            service("mailer.transports"),
            abstract_arg("message bus"),
            service("event_dispatcher").ignore_on_invalid()
        ])?;
    services.alias("mailer", "mailer.mailer")?;
    services.alias(MAILER_INTERFACE, "mailer.mailer")?;
    services
        .set(Some("mailer.transports"), Some(TRANSPORTS))?
        .factory(php_array![
            service("mailer.transport_factory"),
            "fromStrings"
        ])?
        .args(php_array![abstract_arg("transports")])?
        .tag(
            "kernel.reset",
            php_array!["method" => "close", "on_shutdown" => "only"],
        )?;
    services
        .set(Some("mailer.transport_factory"), Some(TRANSPORT))?
        .args(php_array![
            tagged_iterator("mailer.transport_factory", None, PhpArray::new(), true),
            service("mailer.rate_limiter_locator").null_on_invalid()
        ])?;
    services.alias("mailer.default_transport", "mailer.transports")?;
    services.alias(TRANSPORT_INTERFACE, "mailer.default_transport")?;
    services
        .set(
            Some("mailer.messenger.message_handler"),
            Some(MESSAGE_HANDLER),
        )?
        .args(php_array![service("mailer.transports")])?
        .tag("messenger.message_handler", PhpArray::new())?;
    services
        .set(Some("mailer.envelope_listener"), Some(ENVELOPE_LISTENER))?
        .args(php_array![
            abstract_arg("sender"),
            abstract_arg("recipients")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("mailer.message_listener"), Some(MESSAGE_LISTENER))?
        .args(php_array![abstract_arg("headers")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("mailer.message_logger_listener"),
            Some(MESSAGE_LOGGER_LISTENER),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?
        .tag("kernel.test_state", php_array!["keep" => true])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => php_array!["profiler", "test.client"]],
        )?;
    services
        .set(
            Some("mailer.messenger_transport_listener"),
            Some(MESSENGER_TRANSPORT_LISTENER),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("mailer.dkim_signer"), Some(DKIM_SIGNER))?
        .args(php_array![
            abstract_arg("key"),
            abstract_arg("domain"),
            abstract_arg("select"),
            abstract_arg("options"),
            abstract_arg("passphrase")
        ])?;
    services
        .set(Some("mailer.smime_signer"), Some(S_MIME_SIGNER))?
        .args(php_array![
            abstract_arg("certificate"),
            abstract_arg("key"),
            abstract_arg("passphrase"),
            abstract_arg("extraCertificates"),
            abstract_arg("signOptions")
        ])?;
    services
        .set(
            Some("mailer.dkim_signer.listener"),
            Some(DKIM_SIGNED_MESSAGE_LISTENER),
        )?
        .args(php_array![service("mailer.dkim_signer")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("mailer.smime_signer.listener"),
            Some(SMIME_SIGNED_MESSAGE_LISTENER),
        )?
        .args(php_array![service("mailer.smime_signer")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("mailer.smime_encrypter.listener"),
            Some(SMIME_ENCRYPTED_MESSAGE_LISTENER),
        )?
        .args(php_array![
            service("mailer.smime_encrypter.repository"),
            param("mailer.smime_encrypter.cipher"),
            abstract_arg("on_missing_certificate"),
            abstract_arg("encrypt for sender"),
            service("logger").ignore_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "mailer"])?;
    services
        .set(Some("mailer.pgp_signer"), Some(PGP_SIGNER))?
        .args(php_array![
            abstract_arg("secret_key"),
            abstract_arg("public_key"),
            abstract_arg("passphrase"),
            abstract_arg("options")
        ])?;
    services
        .set(
            Some("mailer.pgp_signer.listener"),
            Some(PGP_MIME_SIGNED_MESSAGE_LISTENER),
        )?
        .args(php_array![closure(php_array![
            service("mailer.pgp_signer"),
            "sign"
        ])?])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("mailer.pgp_encrypter"), Some(PGP_ENCRYPTER))?
        .args(php_array![abstract_arg("options")])?;
    services
        .set(
            Some("mailer.pgp_encrypter.listener"),
            Some(PGP_MIME_ENCRYPTED_MESSAGE_LISTENER),
        )?
        .args(php_array![
            service("mailer.pgp_encrypter.repository"),
            closure(php_array![service("mailer.pgp_encrypter"), "encrypt"])?,
            abstract_arg("on_missing_key"),
            abstract_arg("encrypt for sender"),
            service("logger").ignore_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "mailer"])?;
    services
        .set(
            Some("console.command.mailer_test"),
            Some(MAILER_TEST_COMMAND),
        )?
        .args(php_array![service("mailer.transports")])?
        .tag("console.command", PhpArray::new())?;
    services
        .set(Some("mailer.rate_limiter_locator"), Some(SERVICE_LOCATOR))?
        .args(php_array![PhpArray::new()])?
        .tag("container.service_locator", PhpArray::new())?;

    Ok(())
}
