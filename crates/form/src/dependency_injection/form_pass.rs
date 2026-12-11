//! Port of Symfony\Component\Form\DependencyInjection\FormPass.php.
//!
//! `$typeExtensionClass::getExtendedTypes()` runs through the class's
//! metadata in the container's class registry: the method's Rust
//! implementation, else the value it returns.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form DependencyInjection/FormPass.php

use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, ServiceLocatorTagPass, find_and_sort_tagged_services,
};
use symfony_dependency_injection::{ContainerBuilder, Error, Reference, Result};

/// `class FormPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FormPass;

impl FormPass {
    /// `FormPass::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\DependencyInjection\\FormPass";

    /// `new FormPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for FormPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("form.extension") {
            return Ok(());
        }

        let types = process_form_types(container)?;
        let extensions = process_form_type_extensions(container)?;
        let guessers = process_form_type_guessers(container)?;
        let definition = container.get_definition("form.extension")?;
        definition.replace_argument(0, Value::from(types))?;
        definition.replace_argument(1, Value::Array(extensions))?;
        definition.replace_argument(2, guessers)?;
        Ok(())
    }
}

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `$tag[0][$attribute]` when it is set (`isset()`).
fn first_tag_attribute(tag: &PhpArray, attribute: &str) -> Option<Value> {
    let Some(Value::Array(first)) = tag.get(&Key::Int(0)) else {
        return None;
    };
    first
        .get(&Key::from(attribute))
        .filter(|value| !value.is_null())
        .cloned()
}

/// The array key a PHP value is, as `$array[$value]` makes it.
fn key_of(value: &Value) -> Key {
    Key::from_value(value).unwrap_or_else(|| Key::from(string_of(value)))
}

/// `substr($class, 0, strrpos($class, '\\') ?: \strlen($class))`.
fn namespace_of(class: &str) -> &str {
    match class.rfind('\\') {
        Some(position) if position > 0 => &class[..position],
        _ => class,
    }
}

/// `processFormTypes($container)`.
fn process_form_types(container: &mut ContainerBuilder) -> Result<Reference> {
    // Get service locator argument
    let mut services_map = PhpArray::new();
    let mut namespaces = vec!["Symfony\\Component\\Form\\Extension\\Core\\Type".to_owned()];
    let mut csrf_token_ids = PhpArray::new();

    // Builds an array with fully-qualified type class names as keys and service IDs as values
    for (service_id, tag) in container.find_tagged_service_ids("form.type", true)?.iter() {
        // Add form type service to the service locator
        let service_definition = container.get_definition(service_id)?;
        let form_type = service_definition.class().unwrap_or_default();
        services_map.insert(
            Key::from(form_type.as_str()),
            Value::from(Reference::new(service_id)),
        );
        let namespace = namespace_of(&form_type).to_owned();
        if !namespaces.contains(&namespace) {
            namespaces.push(namespace);
        }

        if let Some(token_id) = first_tag_attribute(tag, "csrf_token_id") {
            csrf_token_ids.insert(Key::from(form_type.as_str()), token_id);
        }
    }

    if container.has_definition("console.command.form_debug") {
        let command_definition = container.get_definition("console.command.form_debug")?;
        command_definition.set_argument(
            1_i64,
            Value::Array(PhpArray::list(namespaces.into_iter().map(Value::from))),
        );
        command_definition.set_argument(
            2_i64,
            Value::Array(PhpArray::list(
                services_map.keys().map(|k| Value::from(k.clone())),
            )),
        );
    }

    if !csrf_token_ids.is_empty() && container.has_definition("form.type_extension.csrf") {
        let csrf_extension = container.get_definition("form.type_extension.csrf")?;

        if 8 <= csrf_extension.arguments().len() {
            csrf_extension.replace_argument(7_i64, Value::Array(csrf_token_ids))?;
        }
    }

    ServiceLocatorTagPass::register(container, &services_map, None)
}

/// `$typeExtensionClass::getExtendedTypes()`, through the class registry.
fn extended_types(container: &ContainerBuilder, class: &str) -> Result<Vec<Value>> {
    let registry = container.class_registry();
    let method = registry.class(class).and_then(|metadata| {
        registry
            .find_method(&metadata, "getExtendedTypes")
            .map(|(_, method)| method)
    });
    let Some(method) = method else {
        return Err(Error::new(
            symfony_dependency_injection::ErrorKind::Other("Error".to_owned()),
            format!("Call to undefined method {class}::getExtendedTypes()"),
        ));
    };
    let types = match (method.implementation, method.returns) {
        (Some(implementation), _) => implementation.call(&PhpArray::new())?,
        (None, Some(returns)) => returns,
        (None, None) => {
            return Err(Error::logic(format!(
                "Calling \"{class}::getExtendedTypes()\" needs PHP code to run, which this build-time port does not do; the class metadata must give its return value."
            )));
        }
    };
    match types {
        Value::Array(types) => Ok(types.values().cloned().collect()),
        other => Err(Error::new(
            symfony_dependency_injection::ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{class}::getExtendedTypes(): Return value must be of type iterable, {} returned",
                other.value_name()
            ),
        )),
    }
}

/// `processFormTypeExtensions($container)`.
fn process_form_type_extensions(container: &mut ContainerBuilder) -> Result<PhpArray> {
    let mut type_extensions: Vec<(Key, Vec<Value>)> = Vec::new();
    let mut add = |extended_type: &Value, service_id: &str| {
        let key = key_of(extended_type);
        let reference = Value::from(Reference::new(service_id));
        match type_extensions.iter_mut().find(|(k, _)| *k == key) {
            Some((_, references)) => references.push(reference),
            None => type_extensions.push((key, vec![reference])),
        }
    };
    let mut type_extensions_classes = Vec::new();
    let references = find_and_sort_tagged_services("form.type_extension", container, &[])?;
    for reference in references.values() {
        let service_id = Reference::from_value(reference)
            .map_or_else(|| string_of(reference), |r| r.id().to_owned());
        let service_definition = container.get_definition(&service_id)?;

        let tag = service_definition.tag("form.type_extension");
        let class = Value::from(service_definition.class().unwrap_or_default());
        let type_extension_class =
            string_of(&container.get_parameter_bag().resolve_value(&class, &[])?);

        if let Some(extended_type) = first_tag_attribute(&tag, "extended_type") {
            add(&extended_type, &service_id);
            type_extensions_classes.push(Value::from(type_extension_class));
        } else {
            let mut extends_types = false;

            type_extensions_classes.push(Value::from(type_extension_class.as_str()));
            container.get_reflection_class(Some(&type_extension_class), true)?;
            for extended_type in extended_types(container, &type_extension_class)? {
                add(&extended_type, &service_id);
                extends_types = true;
            }

            if !extends_types {
                return Err(Error::invalid_argument(format!(
                    "The getExtendedTypes() method for service \"{service_id}\" does not return any extended types."
                )));
            }
        }
    }

    let mut arguments = PhpArray::new();
    for (extended_type, extensions) in type_extensions {
        arguments.insert(
            extended_type,
            Value::from(IteratorArgument::new(PhpArray::list(extensions))),
        );
    }

    if container.has_definition("console.command.form_debug") {
        let command_definition = container.get_definition("console.command.form_debug")?;
        command_definition
            .set_argument(3_i64, Value::Array(PhpArray::list(type_extensions_classes)));
    }

    Ok(arguments)
}

/// `processFormTypeGuessers($container)`.
fn process_form_type_guessers(container: &mut ContainerBuilder) -> Result<Value> {
    let mut guessers = Vec::new();
    let mut guessers_classes = Vec::new();
    for service_id in container
        .find_tagged_service_ids("form.type_guesser", true)?
        .keys()
    {
        guessers.push(Value::from(Reference::new(service_id)));

        let service_definition = container.get_definition(service_id)?;
        guessers_classes.push(service_definition.class().map_or(Value::Null, Value::from));
    }

    if container.has_definition("console.command.form_debug") {
        let command_definition = container.get_definition("console.command.form_debug")?;
        command_definition.set_argument(4_i64, Value::Array(PhpArray::list(guessers_classes)));
    }

    Ok(Value::from(IteratorArgument::new(PhpArray::list(guessers))))
}
