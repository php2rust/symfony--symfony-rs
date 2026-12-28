//! The service definitions of `Resources/config/webhook.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/webhook Resources/config/webhook.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

const HEADERS_CONFIGURATOR: &str = "Symfony\\Component\\Webhook\\Server\\HeadersConfigurator";
const HEADER_SIGNATURE_CONFIGURATOR: &str =
    "Symfony\\Component\\Webhook\\Server\\HeaderSignatureConfigurator";
const JSON_BODY_CONFIGURATOR: &str = "Symfony\\Component\\Webhook\\Server\\JsonBodyConfigurator";
const NATIVE_JSON_PAYLOAD_SERIALIZER: &str =
    "Symfony\\Component\\Webhook\\Server\\NativeJsonPayloadSerializer";
const REQUEST_FACTORY: &str = "Symfony\\Component\\Webhook\\Test\\RequestFactory";
const REQUEST_PARSER: &str = "Symfony\\Component\\Webhook\\Client\\RequestParser";
const SEND_WEBHOOK_HANDLER: &str = "Symfony\\Component\\Webhook\\Messenger\\SendWebhookHandler";
const SERIALIZER_PAYLOAD_SERIALIZER: &str =
    "Symfony\\Component\\Webhook\\Server\\SerializerPayloadSerializer";
const TRACEABLE_TRANSPORT: &str = "Symfony\\Component\\Webhook\\Server\\TraceableTransport";
const TRANSPORT: &str = "Symfony\\Component\\Webhook\\Server\\Transport";
const WEBHOOK_CONTROLLER: &str = "Symfony\\Component\\Webhook\\Controller\\WebhookController";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("webhook.transport"), Some(TRANSPORT))?
        .args(php_array![
            abstract_arg("http client"),
            service("webhook.headers_configurator"),
            service("webhook.body_configurator.json"),
            service("webhook.signer")
        ])?;
    services
        .set(
            Some("webhook.headers_configurator"),
            Some(HEADERS_CONFIGURATOR),
        )?
        .args(php_array![
            abstract_arg("event header name"),
            abstract_arg("id header name"),
            abstract_arg("timestamp header name"),
            service("clock").null_on_invalid(),
            abstract_arg("signature format")
        ])?;
    services
        .set(
            Some("webhook.body_configurator.json"),
            Some(JSON_BODY_CONFIGURATOR),
        )?
        .args(php_array![
            abstract_arg("payload serializer"),
            abstract_arg("signature format")
        ])?;
    services.set(
        Some("webhook.payload_serializer.json"),
        Some(NATIVE_JSON_PAYLOAD_SERIALIZER),
    )?;
    services
        .set(
            Some("webhook.payload_serializer.serializer"),
            Some(SERIALIZER_PAYLOAD_SERIALIZER),
        )?
        .args(php_array![service("serializer")])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "serializer"],
        )?;
    services
        .set(Some("webhook.signer"), Some(HEADER_SIGNATURE_CONFIGURATOR))?
        .args(php_array![
            abstract_arg("signing algorithm"),
            abstract_arg("signature header name"),
            abstract_arg("signature format"),
            abstract_arg("timestamp header name")
        ])?;
    services
        .set(
            Some("webhook.messenger.send_handler"),
            Some(SEND_WEBHOOK_HANDLER),
        )?
        .args(php_array![service("webhook.transport")])?
        .tag("messenger.message_handler", PhpArray::new())?;
    services
        .set(Some("webhook.request_parser"), Some(REQUEST_PARSER))?
        .args(php_array![
            abstract_arg("signing algorithm"),
            abstract_arg("signature header name"),
            abstract_arg("event header name"),
            abstract_arg("id header name"),
            abstract_arg("timestamp header name"),
            abstract_arg("signature format"),
            abstract_arg("timestamp tolerance"),
            service("clock").null_on_invalid()
        ])?;
    services
        .alias(REQUEST_PARSER, "webhook.request_parser")?
        .deprecate(
            "symfony/webhook",
            "8.2",
            concat!(
                "The \"%alias_id%\" alias is deprecated, use the ",
                "\"webhook.request_parser\" service, or #[Target('webhook')] ",
                "with ",
                "\"Symfony\\Component\\Webhook\\Client\\RequestParserInterface\", ",
                "instead."
            ),
        )?;
    services
        .set(Some("webhook.controller"), Some(WEBHOOK_CONTROLLER))?
        .public()?
        .args(php_array![
            abstract_arg("user defined parsers"),
            abstract_arg("message bus")
        ])?;
    services
        .set(
            Some("webhook.transport.traceable"),
            Some(TRACEABLE_TRANSPORT),
        )?
        .decorate(
            Some("webhook.transport"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![service(".inner")])?
        .tag("kernel.reset", php_array!["method" => "reset"])?
        .tag("kernel.test_state", php_array!["keep" => true])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "test.service_container"],
        )?;
    services
        .set(Some("webhook.test.request_factory"), Some(REQUEST_FACTORY))?
        .public()?
        .args(php_array![
            abstract_arg("secrets"),
            abstract_arg("signing algorithm"),
            abstract_arg("signature header name"),
            abstract_arg("event header name"),
            abstract_arg("id header name"),
            abstract_arg("timestamp header name"),
            abstract_arg("signature format"),
            service("clock").null_on_invalid()
        ])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "test.service_container"],
        )?;

    Ok(())
}
