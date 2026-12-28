//! Port of `WebhookBundle.php`: the controller that receives webhooks and the transport that sends them
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/webhook WebhookBundle.php

pub mod services;
mod webhook_config;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, config, import};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::definition::DefinitionError;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use self::services::REQUEST_PARSER_INTERFACE;
use crate::dependency_injection::RemoveMissingDependenciesPass;
use crate::server::SignatureFormat;

/// `WebhookBundle::class`.
pub const WEBHOOK_BUNDLE: &str = "Symfony\\Component\\Webhook\\WebhookBundle";
const MESSENGER_BUNDLE: &str = "Symfony\\Component\\Messenger\\MessengerBundle";
const REMOTE_EVENT_BUNDLE: &str = "Symfony\\Component\\RemoteEvent\\RemoteEventBundle";
const NO_PRIVATE_NETWORK_HTTP_CLIENT: &str =
    "Symfony\\Component\\HttpClient\\NoPrivateNetworkHttpClient";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/webhook",
    class_file: "WebhookBundle.php",
    configs: &[("Resources/config/webhook.php", webhook_config::configure)],
};

/// `class WebhookBundle extends AbstractBundle`: the subclass's methods;
/// [`WebhookBundle::bundle`] is `new WebhookBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WebhookBundle;

impl WebhookBundle {
    /// `new WebhookBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(WEBHOOK_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(MESSENGER_BUNDLE, true),
            RequiredBundle::new(REMOTE_EVENT_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for WebhookBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    .can_be_disabled(None)?
    .children()
    .scalar_node("message_bus")?
    .resolves_at_compile_time(true)
    .default_value(Value::from("messenger.default_bus"))?
    .info("The message bus to use.")
    .end()
    .scalar_node("http_client")?
    .resolves_at_compile_time(true)
    .default_value(Value::from("http_client"))?
    .info("The HTTP client to use to send webhooks.")
    .end()
    .array_node("no_private_network", None)?
    .info("Refuse to send webhooks to URLs that resolve to a private network.")
    .can_be_enabled(None)?
    .children()
    .array_node("subnets", None)?
    .info("Subnets in CIDR notation to consider private. Defaults to the standard private subnets.")
    .before_normalization()
    .if_string()
    .then(|v| Ok(Value::Array(PhpArray::list([v]))))
    .end()?
    .scalar_prototype()?
    .end()
    .default_null()?
    .end()
    .array_node("allow_list", None)?
    .info("IPs or subnets in CIDR notation to send to even when they match the private subnets.")
    .before_normalization()
    .if_string()
    .then(|v| Ok(Value::Array(PhpArray::list([v]))))
    .end()?
    .scalar_prototype()?
    .end()
    .end()
    .end()
    .end()
    .scalar_node("event_header_name")?
    .default_value(Value::from("Webhook-Event"))?
    .end()
    .scalar_node("id_header_name")?
    .default_value(Value::from("Webhook-Id"))?
    .end()
    .scalar_node("timestamp_header_name")?
    .default_value(Value::from("Webhook-Timestamp"))?
    .end()
    .scalar_node("signature_header_name")?
    .default_value(Value::from("Webhook-Signature"))?
    .end()
    .scalar_node("signing_algorithm")?
    .default_value(Value::from("sha256"))?
    .end()
    .enum_node("signature_format")?
    .resolves_at_compile_time(true)
    .info("The signature scheme to emit and to require: \"legacy\" (default) for Symfony's historical \"<algo>=<hex>\" over the event name, the id and the body; \"standard\" for the Standard Webhooks \"v1,<base64>\" over the id, the timestamp and the body, which moves the event name from the \"Webhook-Event\" header to the payload's \"type\" key; \"transitional\" for both at once, during a migration.")
    .values(vec!["legacy".into(), "standard".into(), "transitional".into()])?
    .default_value(Value::from("legacy"))?
    .end()
    .integer_node("timestamp_tolerance")?
    .info("How far, in seconds, an incoming Standard Webhooks timestamp may be from the current time before the request is rejected as a replay. Set to 0 to accept any timestamp. Legacy signatures carry no timestamp and are never bounded.")
    .default_value(Value::from(300))?
    .min(0)?
    .end()
    .array_node("routing", None)?
    .normalize_keys(false)
    .use_attribute_as_key("type", true)
    .array_prototype()?
    .children()
    .scalar_node("service")?
    .resolves_at_compile_time(true)
    .info("The id of the request parser service for this type of webhook; defaults to the generic parser of the component, which checks the signature scheme set in \"signature_format\".")
    .default_value(Value::from("webhook.request_parser"))?
    .cannot_be_empty()?
    .end()
    .scalar_node("secret")?
    .default_value(Value::from(""))?
    .info("The secret used to verify incoming request signatures. It must be set in production: with an empty value, depending on the parser, requests from any sender are accepted or every request is rejected.")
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

impl ConfigurableExtensionInterface for WebhookBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        if !config::truthy(config, "enabled") {
            return Ok(());
        }
        import(configurator, "Resources/config/webhook.php")?;

        let mut container = lock(container);
        container.register_alias_for_argument(
            "webhook.request_parser",
            REQUEST_PARSER_INTERFACE,
            Some("webhook.request_parser"),
            Some("webhook"),
        )?;

        let mut parsers = PhpArray::new();
        let mut secrets = PhpArray::new();
        for (ty, entry) in &config::array(config, "routing") {
            let service = config::string(config::at(entry, "service"));
            let secret = config::at(entry, "secret").clone();
            parsers.insert(
                ty.clone(),
                php_array!["parser" => Reference::new(service.as_str()), "secret" => secret.clone()].into(),
            );
            if service == "webhook.request_parser" {
                secrets.insert(ty.clone(), secret);
            }
        }

        let option = |name: &str| config::get(config, name).clone();
        let format = SignatureFormat::try_from_value(&config::string(config::get(
            config,
            "signature_format",
        )))
        .unwrap_or_default();
        let format = services::signature_format_value(format);

        replace_arguments(
            &container,
            "webhook.controller",
            [
                (0, Value::Array(parsers)),
                (
                    1,
                    Reference::new(config::string(config::get(config, "message_bus"))).into(),
                ),
            ],
        )?;
        replace_arguments(
            &container,
            "webhook.body_configurator.json",
            [
                (
                    0,
                    Reference::new("webhook.payload_serializer.serializer").into(),
                ),
                (1, format.clone()),
            ],
        )?;
        replace_arguments(
            &container,
            "webhook.headers_configurator",
            [
                (0, option("event_header_name")),
                (1, option("id_header_name")),
                (2, option("timestamp_header_name")),
                (4, format.clone()),
            ],
        )?;
        replace_arguments(
            &container,
            "webhook.signer",
            [
                (0, option("signing_algorithm")),
                (1, option("signature_header_name")),
                (2, format.clone()),
                (3, option("timestamp_header_name")),
            ],
        )?;
        replace_arguments(
            &container,
            "webhook.request_parser",
            [
                (0, option("signing_algorithm")),
                (1, option("signature_header_name")),
                (2, option("event_header_name")),
                (3, option("id_header_name")),
                (4, option("timestamp_header_name")),
                (5, format.clone()),
                (6, option("timestamp_tolerance")),
            ],
        )?;
        replace_arguments(
            &container,
            "webhook.test.request_factory",
            [
                (0, Value::Array(secrets)),
                (1, option("signing_algorithm")),
                (2, option("signature_header_name")),
                (3, option("event_header_name")),
                (4, option("id_header_name")),
                (5, option("timestamp_header_name")),
                (6, format),
            ],
        )?;

        let mut client_id = config::string(config::get(config, "http_client"));
        let no_private_network = config::array(config, "no_private_network");
        if config::truthy(&no_private_network, "enabled") {
            let http_client =
                container.register("webhook.http_client", Some(NO_PRIVATE_NETWORK_HTTP_CLIENT))?;
            http_client
                .set_arguments(php_array![
                    Reference::new(client_id.as_str()),
                    config::get(&no_private_network, "subnets").clone(),
                    config::get(&no_private_network, "allow_list").clone()
                ])
                .add_tag("kernel.reset", php_array!["method" => "reset"]);

            // Fail when sending only, so that apps that only receive webhooks
            // don't need the HttpClient component
            if !Classes(container.class_registry()).class_exists(NO_PRIVATE_NETWORK_HTTP_CLIENT) {
                http_client
                    .add_error(DefinitionError::Text(
                        "Configuring \"webhook.no_private_network\" requires the HttpClient component. Try running \"composer require symfony/http-client\".".to_owned(),
                    ))
                    .add_tag("container.error", PhpArray::new());
            }
            "webhook.http_client".clone_into(&mut client_id);
        }
        replace_arguments(
            &container,
            "webhook.transport",
            [(0, Reference::new(client_id).into())],
        )?;
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for WebhookBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(RemoveMissingDependenciesPass),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}

/// `$container->getDefinition($id)->replaceArgument($index, $value)...`.
fn replace_arguments<const N: usize>(
    container: &ContainerBuilder,
    id: &str,
    arguments: [(i64, Value); N],
) -> Result<()> {
    let definition = container.get_definition(id)?;
    for (index, value) in arguments {
        definition.replace_argument(index, value)?;
    }
    Ok(())
}
