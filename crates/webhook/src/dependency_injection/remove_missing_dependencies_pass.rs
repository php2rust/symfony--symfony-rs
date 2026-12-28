//! Port of `RemoveMissingDependenciesPass.php`: the services that need the
//! Serializer, the `HttpClient` or a message bus that is not there.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/webhook DependencyInjection/RemoveMissingDependenciesPass.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_dependency_injection::bundle_support::Classes;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::definition::DefinitionError;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

const SCOPING_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\ScopingHttpClient";

/// `RemoveMissingDependenciesPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveMissingDependenciesPass;

impl CompilerPassInterface for RemoveMissingDependenciesPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Webhook\\DependencyInjection\\RemoveMissingDependenciesPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("webhook.transport") {
            return Ok(());
        }

        if !container.has_definition("webhook.payload_serializer.serializer") {
            container
                .get_definition("webhook.body_configurator.json")?
                .replace_argument(0, Reference::new("webhook.payload_serializer.json"))?;
        }

        let transport = container.get_definition("webhook.transport")?;
        let http_client = if container.has_definition("webhook.http_client") {
            container.get_definition("webhook.http_client")?
        } else {
            transport.clone()
        };
        if !has_argument(container, &http_client, 0)? {
            container.remove_definition("webhook.http_client");
            container.remove_definition("webhook.transport.traceable");

            let advice = if Classes(container.class_registry()).class_exists(SCOPING_HTTP_CLIENT) {
                "enabled. Try setting \"framework.http_client.enabled\" to true."
            } else {
                "installed. Try running \"composer require symfony/http-client\"."
            };
            fail(
                &transport,
                format!(
                    "You cannot use the \"webhook transport\" service since the HttpClient component is not {advice}"
                ),
            );
        }

        let controller = container.get_definition("webhook.controller")?;
        if !has_argument(container, &controller, 1)? {
            fail(
                &controller,
                "You cannot use the \"webhook controller\" service since the message bus it is configured with does not exist."
                    .to_owned(),
            );
        }
        Ok(())
    }
}

/// `$container->has((string) $definition->getArgument($index))`.
fn has_argument(container: &ContainerBuilder, definition: &Definition, index: i64) -> Result<bool> {
    let argument = definition.argument(index)?;
    let id = match Reference::from_value(&argument) {
        Some(reference) => reference.id().to_owned(),
        None => argument
            .to_php_string()
            .map_or_else(String::new, |id| id.to_string_lossy().into_owned()),
    };
    Ok(container.has(&id))
}

/// `$definition->setArguments([])->addError($error)->addTag('container.error')`.
fn fail(definition: &Definition, error: String) {
    definition
        .set_arguments(PhpArray::new())
        .add_error(DefinitionError::Text(error))
        .add_tag("container.error", PhpArray::new());
}
