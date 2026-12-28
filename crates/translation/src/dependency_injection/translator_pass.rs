//! Port of Symfony\Component\Translation\DependencyInjection\TranslatorPass.php:
//! gives `translator.default` a service locator of the translation loaders
//! and their formats, `translation.reader` an `addLoader()` call per
//! format, the constraint visitor the constraint names of the validators,
//! and the translation commands Twig's default path and template paths.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation DependencyInjection/TranslatorPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

/// `class TranslatorPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TranslatorPass;

impl TranslatorPass {
    /// `TranslatorPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Translation\\DependencyInjection\\TranslatorPass";
}

/// `array_keys()`'s value of a key.
fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(i) => Value::Int(*i),
        Key::Str(s) => Value::String(s.clone()),
    }
}

/// `$attributes[0][$name]`, null when it is not set.
fn first_attribute(attributes: &PhpArray, name: &str) -> Option<Value> {
    match attributes.get(&Key::Int(0)) {
        Some(Value::Array(first)) => first.get(&Key::from(name)).cloned(),
        _ => None,
    }
}

/// `str_replace('Validator', '', substr(strrchr($className, '\\'), 1))`:
/// the constraint's short name.
fn constraint_name(class: &[u8]) -> Vec<u8> {
    let short = match class.iter().rposition(|&b| b == b'\\') {
        Some(position) => &class[position + 1..],
        // strrchr() gives false, and substr(false, 1) ''.
        None => &[][..],
    };
    let mut name = Vec::with_capacity(short.len());
    let mut rest = short;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix(b"Validator".as_slice()) {
            rest = after;
        } else {
            name.push(rest[0]);
            rest = &rest[1..];
        }
    }
    name
}

/// How many arguments the kernel takes in a translation command's
/// constructor: `1`, its first one, but `0` for the commands of
/// `FrameworkBundle`, which find the kernel through the application.
pub(super) fn kernel_argument(definition: &Definition) -> i64 {
    let of_framework_bundle = definition
        .class()
        .is_some_and(|class| class.starts_with("Symfony\\Bundle\\FrameworkBundle\\"));
    i64::from(!of_framework_bundle)
}

/// `\count($definition->getArguments())`.
fn count(definition: &Definition) -> i64 {
    i64::try_from(definition.arguments().len()).unwrap_or(i64::MAX)
}

impl CompilerPassInterface for TranslatorPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("translator.default") {
            return Ok(());
        }

        let mut loaders = PhpArray::new();
        let mut loader_refs = PhpArray::new();
        for (id, attributes) in container
            .find_tagged_service_ids("translation.loader", true)?
            .iter()
        {
            let key = Key::from(id);
            loader_refs.insert(key.clone(), Value::from(Reference::new(id)));
            let mut formats: Vec<Value> = match loaders.get(&key) {
                Some(Value::Array(formats)) => formats.values().cloned().collect(),
                _ => Vec::new(),
            };
            formats.push(first_attribute(attributes, "alias").unwrap_or(Value::Null));
            if let Some(legacy) = first_attribute(attributes, "legacy-alias")
                && !legacy.is_null()
            {
                formats.push(legacy);
            }
            loaders.insert(key, Value::Array(PhpArray::list(formats)));
        }

        if container.has_definition("translation.reader") {
            let definition = container.get_definition("translation.reader")?;
            for (id, formats) in loaders.iter() {
                let Value::Array(formats) = formats else {
                    continue;
                };
                for format in formats.values() {
                    let reference = loader_refs.get(id).cloned().unwrap_or(Value::Null);
                    definition.add_method_call(
                        "addLoader",
                        PhpArray::list([format.clone(), reference]),
                        false,
                    )?;
                }
            }
        }

        let locator = ServiceLocatorTagPass::register(container, &loader_refs, None)?;
        container
            .find_definition("translator.default")?
            .replace_argument(0, Value::from(locator))?
            .replace_argument(3, Value::Array(loaders))?;

        if container.has_definition("validator")
            && container.has_definition("translation.extractor.visitor.constraint")
        {
            let constraint_visitor =
                container.get_definition("translation.extractor.visitor.constraint")?;
            let mut constraint_class_names = Vec::new();

            for definition in container.get_definitions().values() {
                if !definition.has_tag("validator.constraint_validator") {
                    continue;
                }
                // Resolve constraint validator FQCN even if defined as %foo.validator.class% parameter
                let class = definition.class().map_or(Value::Null, Value::from);
                let class_name = container.get_parameter_bag().resolve_value(&class, &[])?;
                let class_name = class_name.to_php_string().unwrap_or_default();
                // Extraction of the constraint class name from the Constraint Validator FQCN
                constraint_class_names.push(Value::from(PhpString::from(constraint_name(
                    class_name.as_bytes(),
                ))));
            }

            constraint_visitor
                .set_argument(0_i64, Value::Array(PhpArray::list(constraint_class_names)));
        }

        if !container.has_parameter("twig.default_path") {
            return Ok(());
        }

        let paths = match container
            .get_definition("twig.template_iterator")?
            .argument(1_i64)?
        {
            Value::Array(paths) => PhpArray::list(paths.keys().map(key_value)),
            _ => PhpArray::new(),
        };
        let default_path = container.get_parameter("twig.default_path")?;
        if container.has_definition("console.command.translation_debug") {
            let definition = container.get_definition("console.command.translation_debug")?;
            let kernel = kernel_argument(&definition);
            definition.replace_argument(4 + kernel, default_path.clone())?;

            if count(&definition) > 6 + kernel {
                definition.replace_argument(6 + kernel, Value::Array(paths.clone()))?;
            }
        }
        if container.has_definition("console.command.translation_extract") {
            let definition = container.get_definition("console.command.translation_extract")?;
            let kernel = kernel_argument(&definition);
            definition.replace_argument(5 + kernel, default_path)?;

            if count(&definition) > 7 + kernel {
                definition.replace_argument(7 + kernel, Value::Array(paths))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::constraint_name;

    #[test]
    fn constraint_names_drop_every_validator() {
        assert_eq!(
            b"NotBlank".to_vec(),
            constraint_name(b"A\\NotBlankValidator")
        );
        assert_eq!(b"".to_vec(), constraint_name(b"NoNamespaceValidator"));
        assert_eq!(
            b"Foo".to_vec(),
            constraint_name(b"A\\ValidatorFooValidator")
        );
    }
}
