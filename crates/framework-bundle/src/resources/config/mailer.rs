//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\mailer.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/mailer.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_iterator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("mailer.mailer"),
            Some("Symfony\\Component\\Mailer\\Mailer"),
        )?
        .args(php_array![
            service("mailer.transports"),
            abstract_arg("message bus"),
            service("event_dispatcher").ignore_on_invalid(),
        ])?;
    services.alias("mailer", "mailer.mailer")?;
    services.alias(
        "Symfony\\Component\\Mailer\\MailerInterface",
        "mailer.mailer",
    )?;
    services
        .set(
            Some("mailer.transports"),
            Some("Symfony\\Component\\Mailer\\Transport\\Transports"),
        )?
        .factory(php_array![
            service("mailer.transport_factory"),
            "fromStrings",
        ])?
        .args(php_array![abstract_arg("transports")])?;
    services
        .set(
            Some("mailer.transport_factory"),
            Some("Symfony\\Component\\Mailer\\Transport"),
        )?
        .args(php_array![tagged_iterator(
            "mailer.transport_factory",
            None,
            PhpArray::new(),
            true
        ),])?;
    services.alias("mailer.default_transport", "mailer.transports")?;
    services.alias(
        "Symfony\\Component\\Mailer\\Transport\\TransportInterface",
        "mailer.default_transport",
    )?;
    services
        .set(
            Some("mailer.messenger.message_handler"),
            Some("Symfony\\Component\\Mailer\\Messenger\\MessageHandler"),
        )?
        .args(php_array![service("mailer.transports")])?
        .tag("messenger.message_handler", PhpArray::new())?;
    services
        .set(
            Some("mailer.envelope_listener"),
            Some("Symfony\\Component\\Mailer\\EventListener\\EnvelopeListener"),
        )?
        .args(php_array![
            abstract_arg("sender"),
            abstract_arg("recipients"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("mailer.message_listener"),
            Some("Symfony\\Component\\Mailer\\EventListener\\MessageListener"),
        )?
        .args(php_array![abstract_arg("headers")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("mailer.message_logger_listener"),
            Some("Symfony\\Component\\Mailer\\EventListener\\MessageLoggerListener"),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(
            Some("mailer.messenger_transport_listener"),
            Some("Symfony\\Component\\Mailer\\EventListener\\MessengerTransportListener"),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("mailer.dkim_signer"),
            Some("Symfony\\Component\\Mime\\Crypto\\DkimSigner"),
        )?
        .args(php_array![
            abstract_arg("key"),
            abstract_arg("domain"),
            abstract_arg("select"),
            abstract_arg("options"),
            abstract_arg("passphrase"),
        ])?;
    services
        .set(
            Some("mailer.smime_signer"),
            Some("Symfony\\Component\\Mime\\Crypto\\SMimeSigner"),
        )?
        .args(php_array![
            abstract_arg("certificate"),
            abstract_arg("key"),
            abstract_arg("passphrase"),
            abstract_arg("extraCertificates"),
            abstract_arg("signOptions"),
        ])?;
    services
        .set(
            Some("mailer.dkim_signer.listener"),
            Some("Symfony\\Component\\Mailer\\EventListener\\DkimSignedMessageListener"),
        )?
        .args(php_array![service("mailer.dkim_signer")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("mailer.smime_signer.listener"),
            Some("Symfony\\Component\\Mailer\\EventListener\\SmimeSignedMessageListener"),
        )?
        .args(php_array![service("mailer.smime_signer")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("mailer.smime_encrypter.listener"),
            Some("Symfony\\Component\\Mailer\\EventListener\\SmimeEncryptedMessageListener"),
        )?
        .args(php_array![
            service("mailer.smime_encrypter.repository"),
            param("mailer.smime_encrypter.cipher"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("console.command.mailer_test"),
            Some("Symfony\\Component\\Mailer\\Command\\MailerTestCommand"),
        )?
        .args(php_array![service("mailer.transports")])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
