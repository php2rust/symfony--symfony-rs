//! Port of Symfony\Component\Serializer\DependencyInjection\NamedSerializerNestedNormalizersPass.php:
//! gives each named serializer its own instances of the normalizers its
//! normalizers depend on.
//!
//! This runs after autowiring so that autowired arguments are taken into
//! account.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer DependencyInjection/NamedSerializerNestedNormalizersPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::argument::{AbstractArgument, BoundArgument};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::{as_array, string_of};

const NAME_CONVERTER_METADATA_AWARE_ID: &str = "serializer.name_converter.metadata_aware";

const OBJECT_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\ObjectNormalizer";
const SERIALIZER_AWARE_INTERFACE: &str = "Symfony\\Component\\Serializer\\SerializerAwareInterface";
const DENORMALIZER_AWARE_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerAwareInterface";
const NORMALIZER_AWARE_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\NormalizerAwareInterface";
const SERIALIZER_INTERFACE: &str = "Symfony\\Component\\Serializer\\SerializerInterface";
const NORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface";
const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";

/// `final class NamedSerializerNestedNormalizersPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NamedSerializerNestedNormalizersPass;

impl NamedSerializerNestedNormalizersPass {
    /// `NamedSerializerNestedNormalizersPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Serializer\\DependencyInjection\\NamedSerializerNestedNormalizersPass";

    /// `new NamedSerializerNestedNormalizersPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `$config[$key]` of an array value.
fn item(config: &PhpArray, key: &str) -> Value {
    config.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

/// The copies made so far: the id of a service and the id of its copy,
/// in the order they were made.
type Copies = Vec<(String, String)>;

impl CompilerPassInterface for NamedSerializerNestedNormalizersPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_parameter(".serializer.nested_normalizers") {
            return Ok(());
        }

        let config = as_array(&container.get_parameter(".serializer.nested_normalizers")?);
        container
            .get_parameter_bag_mut()
            .remove(".serializer.nested_normalizers")?;

        for (serializer_name, serializer_config) in
            as_array(&item(&config, "named_serializers")).iter()
        {
            let serializer_name = string_of(&serializer_name.to_value());
            let mut serializer_config = as_array(serializer_config);
            serializer_config.insert(
                Key::from("circular_reference_handler"),
                item(&config, "circular_reference_handler"),
            );
            serializer_config.insert(
                Key::from("max_depth_handler"),
                item(&config, "max_depth_handler"),
            );

            let children = as_array(&item(&serializer_config, "children"));
            let mut copies: Copies = Vec::new();
            for (id, child_id) in children.iter() {
                let id = resolve_alias(container, &string_of(&id.to_value()))?;
                let child_id = string_of(child_id);
                if let Some(copy) = copies.iter_mut().find(|(i, _)| *i == id) {
                    copy.1 = child_id;
                } else {
                    copies.push((id, child_id));
                }
            }

            let mut nested_copies: Copies = Vec::new();
            for child_id in children.values() {
                let child_id = string_of(child_id);
                if container.has_definition(&child_id) {
                    let definition = container.get_definition(&child_id)?;
                    copy_nested_normalizers(
                        container,
                        &definition,
                        &serializer_name,
                        &serializer_config,
                        &mut copies,
                        &mut nested_copies,
                    )?;
                }
            }

            let serializer = Reference::new(resolve_alias(
                container,
                &string_of(&item(&serializer_config, "serializer")),
            )?);

            for (_, copy_id) in &nested_copies {
                let definition = container.get_definition(copy_id)?;
                set_serializer(container, &definition, &serializer)?;
            }
        }
        Ok(())
    }
}

/// `copyNestedNormalizers($container, $definition, $serializerName,
/// $config, $copies, $nestedCopies)`.
fn copy_nested_normalizers(
    container: &mut ContainerBuilder,
    definition: &Definition,
    serializer_name: &str,
    config: &PhpArray,
    copies: &mut Copies,
    nested_copies: &mut Copies,
) -> Result<()> {
    let mut arguments = definition.arguments();

    for (index, argument) in definition.arguments().iter() {
        let Some(reference) = Reference::from_value(argument) else {
            continue;
        };

        let id = resolve_alias(container, reference.id())?;

        if copies.iter().any(|(_, copy)| *copy == id) {
            continue;
        }

        let copy_id = if let Some((_, copy)) = copies.iter().find(|(i, _)| *i == id) {
            copy.clone()
        } else {
            if !is_normalizer(container, &id)? {
                continue;
            }

            let copy_id = format!("{id}.{serializer_name}");
            copies.push((id.clone(), copy_id.clone()));
            nested_copies.push((id.clone(), copy_id.clone()));
            let copy = copy_definition(container, &id, config)?;
            let copy = container.set_definition(&copy_id, copy)?;
            copy_nested_normalizers(
                container,
                &copy,
                serializer_name,
                config,
                copies,
                nested_copies,
            )?;
            copy_id
        };

        arguments.insert(
            index.clone(),
            Value::from(Reference::with_behavior(
                copy_id,
                reference.invalid_behavior(),
            )),
        );
    }

    definition.set_arguments(arguments);
    Ok(())
}

/// `copyDefinition($container, $id, $config)`.
fn copy_definition(
    container: &mut ContainerBuilder,
    id: &str,
    config: &PhpArray,
) -> Result<Definition> {
    let copy = container.get_definition(id)?.clone_object();
    copy.set_tags(PhpArray::new());

    let mut arguments = copy.arguments();
    for (index, argument) in copy.arguments().iter() {
        if let Some(reference) = Reference::from_value(argument)
            && resolve_alias(container, reference.id())? == NAME_CONVERTER_METADATA_AWARE_ID
        {
            let name_converter =
                resolve_alias(container, &string_of(&item(config, "name_converter")))?;
            arguments.insert(
                index.clone(),
                Value::from(Reference::with_behavior(
                    name_converter,
                    reference.invalid_behavior(),
                )),
            );
        }
    }
    copy.set_arguments(arguments);

    let mut context = as_array(
        &container
            .get_parameter_bag()
            .resolve_value(&item(config, "default_context"), &[])?,
    );

    let class = copy.class();
    if class
        .as_deref()
        .is_some_and(|class| container.class_registry().is_a(class, OBJECT_NORMALIZER))
    {
        for key in ["circular_reference_handler", "max_depth_handler"] {
            let handler = item(config, key);
            if !handler.is_null() && context.get(&Key::from(key)).is_none() {
                let handler = resolve_alias(container, &string_of(&handler))?;
                context.insert(Key::from(key), Value::from(Reference::new(handler)));
            }
        }
    }

    set_default_context(container, &copy, context)?;

    Ok(copy)
}

/// `setDefaultContext($container, $definition, $context)`: replaces the
/// default context that comes from a binding, as a binding on a child
/// definition would.
fn set_default_context(
    container: &mut ContainerBuilder,
    definition: &Definition,
    context: PhpArray,
) -> Result<()> {
    if definition.factory().is_truthy() {
        return Ok(());
    }
    let Some(class) = container.get_reflection_class(definition.class().as_deref(), false)? else {
        return Ok(());
    };
    let Some((_, constructor)) = container
        .class_registry()
        .find_method(&class, "__construct")
    else {
        return Ok(());
    };

    let bindings = definition.bindings();
    let binding = bindings
        .get(&Key::from("array $defaultContext"))
        .or_else(|| bindings.get(&Key::from("$defaultContext")))
        .and_then(BoundArgument::from_value);
    let mut arguments = definition.arguments();

    if arguments.keys().any(|key| matches!(key, Key::Str(_))) {
        return Ok(());
    }

    for (index, parameter) in constructor.parameters.iter().enumerate() {
        let key = Key::Int(i64::try_from(index).unwrap_or(i64::MAX));
        if parameter.name == "defaultContext" {
            if let Some(argument) = arguments.get(&key)
                && AbstractArgument::from_value(argument).is_none()
                && binding.as_ref().is_none_or(|binding| {
                    let bound = binding
                        .values()
                        .get(&Key::Int(0))
                        .cloned()
                        .unwrap_or(Value::Null);
                    !php2rs_compatibility_tools::value::compare::loose_equals(argument, &bound)
                })
            {
                return Ok(());
            }

            arguments.insert(key, Value::Array(context));
            definition.set_arguments(arguments);
            return Ok(());
        }

        if arguments.get(&key).is_none() {
            // `isDefaultValueAvailable()`, and a default that is not an
            // object.
            match &parameter.default {
                Some(default) if !parameter.is_variadic && !matches!(default, Value::Object(_)) => {
                    arguments.insert(key, default.clone());
                }
                _ => return Ok(()),
            }
        }
    }
    Ok(())
}

/// `setSerializer($container, $definition, $serializer)`.
fn set_serializer(
    container: &mut ContainerBuilder,
    definition: &Definition,
    serializer: &Reference,
) -> Result<()> {
    let Some(class) = container.get_reflection_class(definition.class().as_deref(), false)? else {
        return Ok(());
    };
    let registry = container.class_registry();

    for (interface, method) in [
        (SERIALIZER_AWARE_INTERFACE, "setSerializer"),
        (DENORMALIZER_AWARE_INTERFACE, "setDenormalizer"),
        (NORMALIZER_AWARE_INTERFACE, "setNormalizer"),
    ] {
        if registry.is_a(&class.name, interface) {
            definition.add_method_call(
                method,
                PhpArray::list([Value::from(serializer.clone())]),
                false,
            )?;
        }
    }
    Ok(())
}

/// `isNormalizer($container, $id)`.
fn is_normalizer(container: &mut ContainerBuilder, id: &str) -> Result<bool> {
    if !container.has_definition(id) {
        return Ok(false);
    }
    let class = container.get_definition(id)?.class();
    let Some(class) = container.get_reflection_class(class.as_deref(), false)? else {
        return Ok(false);
    };
    let registry = container.class_registry();
    Ok((registry.is_a(&class.name, NORMALIZER_INTERFACE)
        || registry.is_a(&class.name, DENORMALIZER_INTERFACE))
        && !registry.is_a(&class.name, SERIALIZER_INTERFACE))
}

/// `resolveAlias($container, $id)`.
fn resolve_alias(container: &ContainerBuilder, id: &str) -> Result<String> {
    let mut id = id.to_owned();
    let mut seen: Vec<String> = Vec::new();
    while container.has_alias(&id) && !seen.contains(&id) {
        seen.push(id.clone());
        id = container.get_alias(&id)?.to_string();
    }
    Ok(id)
}
