//! Port of Symfony\Component\Translation\DependencyInjection\LoggingTranslatorPass.php:
//! with `translator.logging` set, `translator.logging` decorates the
//! translator and the translation warmer subscribes to it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation DependencyInjection/LoggingTranslatorPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Result};

use super::data_collector_translator_pass::is_subclass_of;
use super::{TRANSLATOR_BAG_INTERFACE, TRANSLATOR_INTERFACE};

/// `class LoggingTranslatorPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LoggingTranslatorPass;

impl LoggingTranslatorPass {
    /// `LoggingTranslatorPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Translation\\DependencyInjection\\LoggingTranslatorPass";
}

/// `$v[$name]`, when it is set (not null).
fn attribute<'a>(attributes: &'a Value, name: &str) -> Option<&'a Value> {
    attributes
        .as_array()
        .and_then(|a| a.get(&name.into()))
        .filter(|v| !v.is_null())
}

impl CompilerPassInterface for LoggingTranslatorPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_alias("logger") || !container.has_alias("translator") {
            return Ok(());
        }

        if !container.has_parameter("translator.logging")
            || !container.get_parameter("translator.logging")?.is_truthy()
        {
            return Ok(());
        }

        let translator_alias = container.get_alias("translator")?.to_string();
        let definition = container.get_definition(&translator_alias)?;
        let class = container
            .get_parameter_bag()
            .resolve_value(&definition.class().map_or(Value::Null, Value::from), &[])?
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned());

        if container
            .get_reflection_class(Some(&class), true)?
            .is_none()
        {
            return Err(Error::new(
                ErrorKind::InvalidArgument,
                format!(
                    "Class \"{class}\" used for service \"{translator_alias}\" cannot be found."
                ),
            ));
        }

        if !is_subclass_of(container, &class, TRANSLATOR_INTERFACE)
            || !is_subclass_of(container, &class, TRANSLATOR_BAG_INTERFACE)
        {
            return Ok(());
        }

        container
            .get_definition("translator.logging")?
            .set_decorated_service(Some("translator"), None, 0, InvalidBehavior::Exception)?;
        let warmer = container.get_definition("translation.warmer")?;
        let subscriber_attributes = warmer.tag("container.service_subscriber");
        warmer.clear_tag("container.service_subscriber");

        for (_, v) in subscriber_attributes.iter() {
            let is_translator = |name: &str| {
                attribute(v, name).is_some_and(|value| {
                    value
                        .to_php_string()
                        .is_some_and(|s| s.as_bytes() == b"translator")
                })
            };
            if !is_translator("id") && !is_translator("key") {
                warmer.add_tag(
                    "container.service_subscriber",
                    v.as_array().cloned().unwrap_or_else(PhpArray::new),
                );
            }
        }
        warmer.add_tag(
            "container.service_subscriber",
            php_array!["key" => "translator", "id" => "translator.logging.inner"],
        );

        Ok(())
    }
}
