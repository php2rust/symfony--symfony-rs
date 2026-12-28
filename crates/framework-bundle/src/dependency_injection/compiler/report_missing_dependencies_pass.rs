//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\ReportMissingDependenciesPass.php:
//! reports the services this bundle cannot wire, because the component
//! bundle that would provide what they depend on registered nothing.
//! Services that can simply disappear carry the
//! `container.remove_if_missing` tag, which the container acts on.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/ReportMissingDependenciesPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray};
use symfony_dependency_injection::bundle_support::Classes;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, DefinitionError, Reference, Result,
};

const SCOPING_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\ScopingHttpClient";
const SERIALIZER: &str = "Symfony\\Component\\Serializer\\Serializer";

/// `ReportMissingDependenciesPass`.
#[derive(Debug, Clone, Default)]
pub struct ReportMissingDependenciesPass;

impl ReportMissingDependenciesPass {
    /// `ReportMissingDependenciesPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\ReportMissingDependenciesPass";

    /// `new ReportMissingDependenciesPass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `serializerOf($container, $id)`.
fn serializer_of(container: &ContainerBuilder, id: &str) -> Result<Option<String>> {
    if !container.has_definition(id) {
        return Ok(None);
    }

    let arguments = container.get_definition(id)?.arguments();
    Ok(arguments
        .get(&Key::Int(0))
        .and_then(Reference::from_value)
        .map(|serializer| serializer.id().to_owned()))
}

/// `reportMissing($container, $id, $message)`.
fn report_missing(
    container: &ContainerBuilder,
    id: &str,
    message: String,
) -> Result<Option<Definition>> {
    if !container.has_definition(id) {
        return Ok(None);
    }

    let definition = container.get_definition(id)?;
    definition
        .set_arguments(PhpArray::new())
        .add_error(DefinitionError::Text(message))
        .add_tag("container.error", PhpArray::new());
    Ok(Some(definition))
}

impl CompilerPassInterface for ReportMissingDependenciesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let classes = Classes(container.class_registry());
        if !container.has("http_client") {
            report_missing(
                container,
                "webhook.transport",
                format!(
                    "You cannot use the \"webhook transport\" service since the HttpClient component is not {}",
                    if classes.class_exists(SCOPING_HTTP_CLIENT) {
                        "enabled. Try setting \"http_client.enabled\" to true."
                    } else {
                        "installed. Try running \"composer require symfony/http-client\"."
                    }
                ),
            )?;
        }

        if !container.has("serializer")
            && matches!(
                serializer_of(container, "argument_resolver.request_payload")?.as_deref(),
                Some("serializer") | None
            )
            && let Some(definition) = report_missing(
                container,
                "argument_resolver.request_payload",
                format!(
                    "You can neither use \"#[MapRequestPayload]\" nor \"#[MapQueryString]\" since the Serializer component is not {}",
                    if classes.class_exists(SERIALIZER) {
                        "enabled. Try setting \"serializer.enabled\" to true."
                    } else {
                        "installed. Try running \"composer require symfony/serializer-pack\"."
                    }
                ),
            )?
        {
            definition.clear_tag("kernel.event_subscriber");
        }
        Ok(())
    }
}
