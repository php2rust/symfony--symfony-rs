//! Port of Symfony\Component\Form\DependencyInjection\FormPass.php.
//!
//! `$typeExtensionClass::getExtendedTypes()` runs through the class's
//! metadata in the container's class registry: the method's Rust
//! implementation, else the value it returns.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form DependencyInjection/FormPass.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, Visibility,
};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, ServiceLocatorTagPass, find_and_sort_tagged_services,
};
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Reference, Result};

use crate::attribute::{AsFormType, FormField};
use crate::data_class_type;
use crate::extension::core::types::form_type;
use crate::form_registry::is_type_class;
use crate::util::StringUtil;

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

/// The definitions of the data class types, by the data class.
type DataClassTypes = Vec<(String, Definition)>;

/// `$class->getAttributes($attribute, \ReflectionAttribute::IS_INSTANCEOF)[0]`.
fn first_attribute<'a>(
    registry: &ClassRegistry,
    attributes: &'a [AttributeMetadata],
    attribute: &str,
) -> Option<&'a AttributeMetadata> {
    attributes.iter().find(|candidate| {
        let class = candidate.class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(attribute) || registry.is_a(class, attribute)
    })
}

/// `$reflector->getProperty($name)->class`: the class that declares the
/// property a class sees.
fn declaring_class(registry: &ClassRegistry, class: &ClassMetadata, name: &str) -> Option<String> {
    let declares = |class: &ClassMetadata| class.properties.iter().any(|p| p.name == name);
    if declares(class) {
        return Some(class.name.clone());
    }
    let mut current = class.parent.as_deref().and_then(|p| registry.class(p));
    while let Some(class) = current {
        if class
            .properties
            .iter()
            .any(|p| p.name == name && p.visibility != Visibility::Private)
        {
            return Some(class.name.clone());
        }
        current = class.parent.as_deref().and_then(|p| registry.class(p));
    }
    None
}

/// `createDataClassTypeDefinition($container, $class)`.
fn create_data_class_type_definition(
    container: &mut ContainerBuilder,
    class: &str,
) -> Result<Definition> {
    let reflector = container.get_reflection_class(Some(class), true)?;
    // the resource registered by getReflectionClass() ignores the attributes of private properties
    container.add_object_resource(class)?;
    let registry = container.class_registry();

    let attribute = reflector.as_ref().and_then(|reflector| {
        first_attribute(&registry, &reflector.attributes, AsFormType::CLASS).cloned()
    });
    let (Some(reflector), Some(attribute)) = (reflector, attribute) else {
        return Err(Error::invalid_argument(format!(
            "The class \"{class}\" is tagged \"form.data_class\" but has no #[AsFormType] attribute."
        )));
    };
    let options = AsFormType::from_arguments(&attribute.arguments).options;

    if options.contains_key(&Key::from("data_class")) {
        return Err(Error::invalid_argument(format!(
            "The \"data_class\" option cannot be set on the #[AsFormType] attribute of class \"{class}\", the class itself is the data class."
        )));
    }
    validate_option_values(
        &options,
        &format!("the #[AsFormType] attribute of class \"{class}\""),
        "",
    )?;

    // the closest parent class with #[AsFormType] adds its fields through its own type, so only the classes below it are read
    let mut parent = form_type::CLASS.to_owned();
    let mut declaring_classes = vec![Arc::clone(&reflector)];
    let mut current = Some(Arc::clone(&reflector));
    while let Some(parent_reflector) = current
        .and_then(|class| class.parent.clone())
        .and_then(|name| registry.class(&name))
    {
        if first_attribute(&registry, &parent_reflector.attributes, AsFormType::CLASS).is_some() {
            parent.clone_from(&parent_reflector.name);
            break;
        }
        declaring_classes.push(Arc::clone(&parent_reflector));
        current = Some(parent_reflector);
    }

    let mut fields = PhpArray::new();
    for declaring in declaring_classes.iter().rev() {
        for property in &declaring.properties {
            let Some(attribute) =
                first_attribute(&registry, &property.attributes, FormField::CLASS)
            else {
                continue;
            };
            // a property redeclared by a child class is read from that child class
            if property.visibility != Visibility::Private
                && declaring_class(&registry, &reflector, &property.name).as_ref()
                    != Some(&declaring.name)
            {
                continue;
            }
            let (name, field) = data_class_field(&registry, declaring, &property.name, attribute)?;
            let context = field_context(declaring, &property.name);
            if fields.contains_key(&name) {
                return Err(Error::invalid_argument(format!(
                    "Duplicate field \"{}\" declared on {context}.",
                    String::from_utf8_lossy(&name.bytes())
                )));
            }
            validate_option_values(&field.options, &context, "")?;

            fields.insert(
                name,
                Value::Array(PhpArray::list([
                    field.type_.map_or(Value::Null, Value::from),
                    Value::Array(field.options),
                ])),
            );
        }
    }

    let block_prefix = StringUtil::fqcn_to_block_prefix(class.as_bytes())
        .map_or_else(|| Value::from(""), Value::String);

    // escape option values so that "%" is kept verbatim when the definition is resolved
    let parameter_bag = container.get_parameter_bag();
    let arguments = PhpArray::list([
        Value::from(class),
        Value::from(parent),
        block_prefix,
        parameter_bag.escape_value(&Value::Array(fields)),
        parameter_bag.escape_value(&Value::Array(options)),
    ]);
    Ok(Definition::new(Some(data_class_type::CLASS), arguments))
}

/// `the #[FormField] attribute of property "Class::$name"`.
fn field_context(class: &ClassMetadata, property: &str) -> String {
    format!(
        "the #[FormField] attribute of property \"{}::${property}\"",
        class.name
    )
}

/// The name of the field a `#[FormField]` attribute declares, and its type
/// and options.
fn data_class_field(
    registry: &ClassRegistry,
    class: &ClassMetadata,
    property: &str,
    attribute: &AttributeMetadata,
) -> Result<(Key, FormField)> {
    let mut field = FormField::from_arguments(&attribute.arguments);

    if let Some(type_) = field
        .type_
        .as_deref()
        .filter(|type_| registry.class(type_).is_none() && !is_type_class(type_))
    {
        return Err(Error::invalid_argument(format!(
            "The form type \"{type_}\" declared on {} does not exist.",
            field_context(class, property)
        )));
    }

    let Some(name) = field.name.take() else {
        return Ok((Key::from(property), field));
    };
    let property_path = Key::from("property_path");
    if field
        .options
        .get(&property_path)
        .is_some_and(|path| !path.is_null())
    {
        return Err(Error::invalid_argument(format!(
            "The \"name\" argument of {} cannot be combined with the \"property_path\" option.",
            field_context(class, property)
        )));
    }
    field.options.insert(property_path, Value::from(property));
    Ok((Key::from(name.as_str()), field))
}

/// `getGuessedFields($dataClassTypes)`: the fields that have no type, for
/// which the type guessers are called.
fn get_guessed_fields(data_class_types: &DataClassTypes) -> PhpArray {
    let definition_of = |class: &str| {
        data_class_types
            .iter()
            .find(|(name, _)| name == class)
            .map(|(_, definition)| definition)
    };
    let mut guessed_fields = PhpArray::new();

    for (class, definition) in data_class_types {
        let mut fields = PhpArray::new();

        // the parent types add their fields to the form of the child class, so the guessers are called with the child class
        let mut current = Some(definition);
        while let Some(definition) = current {
            let arguments = definition.arguments();
            if let Some(Value::Array(definition_fields)) = arguments.get(&Key::Int(3)) {
                for (name, field) in definition_fields.iter() {
                    let Value::Array(field) = field else { continue };
                    if field
                        .get(&Key::Int(0))
                        .is_some_and(|type_| !type_.is_null())
                    {
                        continue;
                    }
                    let property = match field.get(&Key::Int(1)) {
                        Some(Value::Array(options)) => options.get(&Key::from("property_path")),
                        _ => None,
                    };
                    let property = property.filter(|path| {
                        matches!(path, Value::String(path) if !path.as_bytes().is_empty()
                            && !path.as_bytes().iter().any(|byte| b".[]?\\".contains(byte)))
                    });
                    let property = property.cloned().unwrap_or_else(|| name.to_value());
                    fields.insert(name.clone(), property);
                }
            }
            current = arguments
                .get(&Key::Int(1))
                .and_then(|parent| definition_of(&string_of(parent)));
        }

        if !fields.is_empty() {
            guessed_fields.insert(
                Key::from(class.as_str()),
                Value::Array(PhpArray::list(fields.values().cloned())),
            );
        }
    }

    guessed_fields
}

/// `validateOptionValues($options, $context, $path)`.
fn validate_option_values(options: &PhpArray, context: &str, path: &str) -> Result<()> {
    for (name, value) in options.iter() {
        let name = name.bytes();
        let name = String::from_utf8_lossy(&name);
        let name = if path.is_empty() || path == "0" {
            name.into_owned()
        } else {
            format!("{path}[{name}]")
        };

        match value {
            Value::Array(values) => validate_option_values(values, context, &name)?,
            Value::Object(object)
                if !object.instance_of("UnitEnum") && Reference::from_value(value).is_none() =>
            {
                return Err(Error::invalid_argument(format!(
                    "The \"{name}\" option declared on {context} contains a value of type \"{}\"; only scalar, array, enum and service reference values can be compiled. Use a form type class or a type extension for dynamic options.",
                    value.debug_type()
                )));
            }
            _ => {}
        }
    }
    Ok(())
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

    let mut data_classes = Vec::new();
    let mut data_class_types: DataClassTypes = Vec::new();
    // abstract data classes get a type too, they can be the parent type of concrete ones
    let ids: Vec<String> = container
        .find_tagged_resource_ids("form.data_class", false)?
        .keys()
        .map(ToString::to_string)
        .collect();
    for id in ids {
        let class = container.get_definition(&id)?.class().unwrap_or_default();
        let type_id = format!(".form.data_class_type.{class}");
        let definition = create_data_class_type_definition(container, &class)?;
        container.set_definition(&type_id, definition.clone())?;
        match data_class_types.iter_mut().find(|(name, _)| *name == class) {
            Some((_, current)) => *current = definition,
            None => data_class_types.push((class.clone(), definition)),
        }

        services_map.insert(
            Key::from(class.as_str()),
            Value::from(Reference::new(&type_id)),
        );
        let namespace = namespace_of(&class).to_owned();
        if !namespaces.contains(&namespace) {
            namespaces.push(namespace);
        }
        data_classes.push(Value::from(class));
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
        command_definition.set_argument(
            "$dataClassTypes",
            Value::Array(PhpArray::list(data_classes)),
        );
    }

    if container.has_definition("form.type_guesser.type_info.cache_warmer") {
        container
            .get_definition("form.type_guesser.type_info.cache_warmer")?
            .replace_argument(0_i64, Value::Array(get_guessed_fields(&data_class_types)))?;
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
