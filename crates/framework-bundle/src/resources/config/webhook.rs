//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\webhook.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/webhook.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("webhook.transport"),
            Some("Symfony\\Component\\Webhook\\Server\\Transport"),
        )?
        .args(php_array![
            service("http_client"),
            service("webhook.headers_configurator"),
            service("webhook.body_configurator.json"),
            service("webhook.signer"),
        ])?;
    services
        .set(
            Some("webhook.headers_configurator"),
            Some("Symfony\\Component\\Webhook\\Server\\HeadersConfigurator"),
        )?
        .args(php_array![
            abstract_arg("event header name"),
            abstract_arg("id header name"),
        ])?;
    services
        .set(
            Some("webhook.body_configurator.json"),
            Some("Symfony\\Component\\Webhook\\Server\\JsonBodyConfigurator"),
        )?
        .args(php_array![abstract_arg("payload serializer")])?;
    services.set(
        Some("webhook.payload_serializer.json"),
        Some("Symfony\\Component\\Webhook\\Server\\NativeJsonPayloadSerializer"),
    )?;
    services
        .set(
            Some("webhook.payload_serializer.serializer"),
            Some("Symfony\\Component\\Webhook\\Server\\SerializerPayloadSerializer"),
        )?
        .args(php_array![service("serializer")])?;
    services
        .set(
            Some("webhook.signer"),
            Some("Symfony\\Component\\Webhook\\Server\\HeaderSignatureConfigurator"),
        )?
        .args(php_array![
            abstract_arg("signing algorithm"),
            abstract_arg("signature header name"),
        ])?;
    services
        .set(
            Some("webhook.messenger.send_handler"),
            Some("Symfony\\Component\\Webhook\\Messenger\\SendWebhookHandler"),
        )?
        .args(php_array![service("webhook.transport")])?
        .tag("messenger.message_handler", PhpArray::new())?;
    services
        .set(
            Some("webhook.request_parser"),
            Some("Symfony\\Component\\Webhook\\Client\\RequestParser"),
        )?
        .args(php_array![
            abstract_arg("signing algorithm"),
            abstract_arg("signature header name"),
            abstract_arg("event header name"),
            abstract_arg("id header name"),
        ])?;
    services.alias(
        "Symfony\\Component\\Webhook\\Client\\RequestParser",
        "webhook.request_parser",
    )?;
    services
        .set(
            Some("webhook.controller"),
            Some("Symfony\\Component\\Webhook\\Controller\\WebhookController"),
        )?
        .public()?
        .args(php_array![
            abstract_arg("user defined parsers"),
            abstract_arg("message bus"),
        ])?;

    Ok(())
}
