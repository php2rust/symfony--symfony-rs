//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\TranslationUpdateCommandPass.php:
//! removes the `translation:extract` command when the translation writer
//! has no `getFormats()` method.
//!
//! `method_exists()` is answered by the container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/TranslationUpdateCommandPass.php

use php_value::Value;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Result};

/// `TranslationUpdateCommandPass`.
#[derive(Debug, Clone, Default)]
pub struct TranslationUpdateCommandPass;

impl TranslationUpdateCommandPass {
    /// `TranslationUpdateCommandPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\TranslationUpdateCommandPass";

    /// `new TranslationUpdateCommandPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for TranslationUpdateCommandPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("console.command.translation_extract") {
            return Ok(());
        }

        let class = container
            .find_definition("translation.writer")?
            .class()
            .map_or(Value::Null, |c| Value::from(c.as_str()));
        let translation_writer_class = container.get_parameter_bag().resolve_value(&class, &[])?;

        // method_exists($translationWriterClass, 'getFormats')
        let Some(class) = translation_writer_class
            .to_php_string()
            .filter(|_| matches!(translation_writer_class, Value::String(_)))
        else {
            return Err(Error::new(
                ErrorKind::Other("TypeError".to_string()),
                format!(
                    "method_exists(): Argument #1 ($object_or_class) must be of type object|string, {} given",
                    translation_writer_class.value_name()
                ),
            ));
        };
        let class = class.to_string_lossy();
        let registry = container.class_registry();
        let has_method = registry
            .class(&class)
            .is_some_and(|metadata| registry.find_method(&metadata, "getFormats").is_some());
        if !has_method {
            container.remove_definition("console.command.translation_extract");
        }
        Ok(())
    }
}
