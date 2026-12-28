//! Port of Symfony\Component\Serializer\DependencyInjection\SerializerPass.php:
//! gives the `serializer` service (and each named serializer) the services
//! tagged `serializer.normalizer` and `serializer.encoder`, sorted by
//! priority, and binds their `array $defaultContext` argument.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer DependencyInjection/SerializerPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::argument::BoundArgument;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, find_and_sort_tagged_services,
};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Index, InvalidBehavior, Reference, Result,
};

use super::{array_unique, as_array, runtime_exception, string_of};

const NAME_CONVERTER_METADATA_AWARE_ID: &str = "serializer.name_converter.metadata_aware";

const OBJECT_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\ObjectNormalizer";
const TRACEABLE_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Debug\\TraceableNormalizer";
const TRACEABLE_ENCODER: &str = "Symfony\\Component\\Serializer\\Debug\\TraceableEncoder";
const SERIALIZER_INTERFACE: &str = "Symfony\\Component\\Serializer\\SerializerInterface";
const NORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface";
const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";

/// `class SerializerPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SerializerPass;

impl SerializerPass {
    /// `SerializerPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Serializer\\DependencyInjection\\SerializerPass";

    /// `new SerializerPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `$container->hasParameter($name) ? $container->getParameter($name) : null`.
fn optional_parameter(container: &ContainerBuilder, name: &str) -> Result<Option<Value>> {
    if container.has_parameter(name) {
        container.get_parameter(name).map(Some)
    } else {
        Ok(None)
    }
}

/// `(string) $reference`.
fn id_of(value: &Value) -> String {
    Reference::from_value(value).map_or_else(|| string_of(value), |r| r.id().to_owned())
}

impl CompilerPassInterface for SerializerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("serializer") {
            return Ok(());
        }

        let named_serializers = optional_parameter(container, ".serializer.named_serializers")?
            .map_or_else(PhpArray::new, |v| as_array(&v));

        create_named_serializer_tags(
            container,
            "serializer.normalizer",
            "include_built_in_normalizers",
            &named_serializers,
        )?;
        create_named_serializer_tags(
            container,
            "serializer.encoder",
            "include_built_in_encoders",
            &named_serializers,
        )?;

        let normalizers =
            find_and_sort_tagged_services("serializer.normalizer.default", container, &[])?;
        if normalizers.is_empty() {
            return Err(runtime_exception(
                "You must tag at least one service as \"serializer.normalizer\" to use the \"serializer\" service.",
            ));
        }

        let encoders = find_and_sort_tagged_services("serializer.encoder.default", container, &[])?;
        if encoders.is_empty() {
            return Err(runtime_exception(
                "You must tag at least one service as \"serializer.encoder\" to use the \"serializer\" service.",
            ));
        }

        let mut default_context = PhpArray::new();
        if container.has_parameter("serializer.default_context") {
            default_context = as_array(&container.get_parameter("serializer.default_context")?);
            container
                .get_parameter_bag_mut()
                .remove("serializer.default_context")?;
            container
                .get_definition("serializer")?
                .set_argument("$defaultContext", Value::Array(default_context.clone()));
        }

        let circular_reference_handler =
            optional_parameter(container, ".serializer.circular_reference_handler")?
                .filter(|v| !v.is_null())
                .map(|v| string_of(&v));
        let max_depth_handler = optional_parameter(container, ".serializer.max_depth_handler")?
            .filter(|v| !v.is_null())
            .map(|v| string_of(&v));

        let services: Vec<String> = normalizers
            .values()
            .chain(encoders.values())
            .map(id_of)
            .collect();
        bind_default_context(
            container,
            &services,
            &default_context,
            circular_reference_handler.as_deref(),
            max_depth_handler.as_deref(),
        )?;

        configure_serializer(container, "serializer", normalizers, encoders, "default")?;

        if !named_serializers.is_empty() {
            configure_named_serializers(
                container,
                circular_reference_handler.as_deref(),
                max_depth_handler.as_deref(),
            )?;
        }
        Ok(())
    }
}

/// `createNamedSerializerTags($container, $tagName, $configName, $namedSerializers)`.
fn create_named_serializer_tags(
    container: &mut ContainerBuilder,
    tag_name: &str,
    config_name: &str,
    named_serializers: &PhpArray,
) -> Result<()> {
    let serializer_names: Vec<String> = named_serializers
        .keys()
        .map(|k| string_of(&k.to_value()))
        .collect();
    let with_built_in: Vec<String> = named_serializers
        .iter()
        .filter(|(_, config)| {
            as_array(config)
                .get(&Key::from(config_name))
                .is_some_and(Value::is_truthy)
        })
        .map(|(name, _)| string_of(&name.to_value()))
        .collect();

    for (service_id, tags) in container.find_tagged_service_ids(tag_name, false)?.iter() {
        let definition = container.get_definition(service_id)?;

        let mut tags: Vec<PhpArray> = tags.values().map(as_array).collect();
        if tags.iter().any(|tag| !tag.is_empty()) {
            tags.retain(|tag| !tag.is_empty());
        }

        for mut tag in tags {
            let mut names: Vec<String> = match tag.get(&Key::from("serializer")) {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::Array(names)) => names.values().map(string_of).collect(),
                Some(name) => vec![string_of(name)],
            };

            if names.is_empty() {
                names = vec!["default".to_owned()];
            } else if names.iter().any(|n| n == "*") {
                let mut all = vec!["default".to_owned()];
                all.extend(serializer_names.iter().cloned());
                names = array_unique(all);
            }

            if tag
                .get(&Key::from("built_in"))
                .is_some_and(Value::is_truthy)
            {
                let mut all = vec!["default".to_owned()];
                all.extend(names);
                all.extend(with_built_in.iter().cloned());
                names = array_unique(all);
            }

            tag.remove(&Key::from("serializer"));
            tag.remove(&Key::from("built_in"));

            for name in names {
                definition.add_tag(&format!("{tag_name}.{name}"), tag.clone());
            }
        }
    }
    Ok(())
}

/// `bindDefaultContext($container, $services, $defaultContext, ...)`.
fn bind_default_context(
    container: &ContainerBuilder,
    services: &[String],
    default_context: &PhpArray,
    circular_reference_handler: Option<&str>,
    max_depth_handler: Option<&str>,
) -> Result<()> {
    let registry = container.class_registry();
    for id in services {
        let definition = container.get_definition(id)?;

        let mut context = default_context.clone();
        let is_object_normalizer = resolve_class(container, id)?.is_some_and(|class| {
            class.eq_ignore_ascii_case(OBJECT_NORMALIZER)
                || registry.is_a(&class, OBJECT_NORMALIZER)
        });
        if is_object_normalizer {
            if let Some(handler) = circular_reference_handler {
                let key = Key::from("circular_reference_handler");
                if context.get(&key).is_none() {
                    context.insert(key, Value::from(Reference::new(handler)));
                }
            }
            if let Some(handler) = max_depth_handler {
                let key = Key::from("max_depth_handler");
                if context.get(&key).is_none() {
                    context.insert(key, Value::from(Reference::new(handler)));
                }
            }
        }

        let mut bindings = PhpArray::new();
        bindings.insert(
            Key::from("array $defaultContext"),
            BoundArgument::new(Value::Array(context), false, 0, None).to_value(),
        );
        for (key, value) in definition.bindings().iter() {
            if bindings.get(key).is_none() {
                bindings.insert(key.clone(), value.clone());
            }
        }
        definition.set_bindings(&bindings);
    }
    Ok(())
}

/// `configureSerializer($container, $id, $normalizers, $encoders, $serializerName)`.
fn configure_serializer(
    container: &mut ContainerBuilder,
    id: &str,
    mut normalizers: PhpArray,
    mut encoders: PhpArray,
    serializer_name: &str,
) -> Result<()> {
    if container.get_parameter("kernel.debug")?.is_truthy()
        && container.has_definition("serializer.data_collector")
    {
        for (services, prefix, class) in [
            (
                &mut normalizers,
                ".debug.serializer.normalizer.",
                TRACEABLE_NORMALIZER,
            ),
            (
                &mut encoders,
                ".debug.serializer.encoder.",
                TRACEABLE_ENCODER,
            ),
        ] {
            for (key, service) in services.clone().iter() {
                let definition =
                    container.register(&format!("{prefix}{}", id_of(service)), Some(class))?;
                definition.set_arguments(PhpArray::list([
                    service.clone(),
                    Value::from(Reference::new("serializer.data_collector")),
                    Value::from(serializer_name),
                ]));
                services.insert(key.clone(), definition.to_value());
            }
        }
    }

    let serializer_definition = container.get_definition(id)?;
    serializer_definition.replace_argument(0, Value::Array(normalizers))?;
    serializer_definition.replace_argument(1, Value::Array(encoders))?;
    Ok(())
}

/// `configureNamedSerializers($container, $circularReferenceHandler, $maxDepthHandler)`.
#[expect(clippy::too_many_lines, reason = "one upstream method")]
fn configure_named_serializers(
    container: &mut ContainerBuilder,
    circular_reference_handler: Option<&str>,
    max_depth_handler: Option<&str>,
) -> Result<()> {
    let default_serializer_name_converter =
        optional_parameter(container, ".serializer.name_converter")?
            .filter(|v| !v.is_null())
            .map(|v| string_of(&v));
    let mut nested_normalizers = PhpArray::new();

    let named = as_array(&container.get_parameter(".serializer.named_serializers")?);
    for (serializer_name, config) in named.iter() {
        let serializer_name = string_of(&serializer_name.to_value());
        let config = as_array(config);
        let default_context = config
            .get(&Key::from("default_context"))
            .map_or_else(PhpArray::new, as_array);
        let name_converter = config
            .get(&Key::from("name_converter"))
            .filter(|v| !v.is_null())
            .map(string_of);
        let serializer_id = format!("serializer.{serializer_name}");

        let normalizers = find_and_sort_tagged_services(
            format!("serializer.normalizer.{serializer_name}").as_str(),
            container,
            &[],
        )?;
        if normalizers.is_empty() {
            return Err(runtime_exception(format!(
                "The named serializer \"{serializer_name}\" requires at least one registered normalizer. Tag the normalizers as \"serializer.normalizer\" with the \"serializer\" attribute set to \"{serializer_name}\"."
            )));
        }

        let encoders = find_and_sort_tagged_services(
            format!("serializer.encoder.{serializer_name}").as_str(),
            container,
            &[],
        )?;
        if encoders.is_empty() {
            return Err(runtime_exception(format!(
                "The named serializer \"{serializer_name}\" requires at least one registered encoder. Tag the encoders as \"serializer.encoder\" with the \"serializer\" attribute set to \"{serializer_name}\"."
            )));
        }

        let name_converter = if default_serializer_name_converter == name_converter {
            NAME_CONVERTER_METADATA_AWARE_ID.to_owned()
        } else {
            build_child_name_converter_definition(container, name_converter.as_deref())?
        };

        let debug = container.get_parameter("kernel.debug")?.is_truthy()
            && container.has_definition("debug.serializer");
        let mut children: Vec<(String, String)> = Vec::new();
        let normalizers = build_child_definitions(
            container,
            &serializer_name,
            &normalizers,
            &name_converter,
            &mut children,
        )?;
        let encoders = build_child_definitions(
            container,
            &serializer_name,
            &encoders,
            &name_converter,
            &mut children,
        )?;

        let child_ids: Vec<String> = children.iter().map(|(_, child)| child.clone()).collect();
        bind_default_context(
            container,
            &child_ids,
            &default_context,
            circular_reference_handler,
            max_depth_handler,
        )?;

        let mut nested = PhpArray::new();
        nested.insert(
            Key::from("serializer"),
            Value::from(if debug {
                format!("debug.{serializer_id}.inner")
            } else {
                serializer_id.clone()
            }),
        );
        nested.insert(
            Key::from("name_converter"),
            Value::from(name_converter.as_str()),
        );
        nested.insert(
            Key::from("default_context"),
            Value::Array(default_context.clone()),
        );
        let mut children_array = PhpArray::new();
        for (id, child) in &children {
            children_array.insert(Key::from(id.as_str()), Value::from(child.as_str()));
        }
        nested.insert(Key::from("children"), Value::Array(children_array));
        nested_normalizers.insert(Key::from(serializer_name.as_str()), Value::Array(nested));

        container
            .register_child(&serializer_id, "serializer")?
            .set_argument("$defaultContext", Value::Array(default_context))
            .set_argument("$sharedCacheKey", Value::Null)
            .add_tag(
                "kernel.reset",
                [
                    ("method", "shutdown"),
                    ("on_invalid", "ignore"),
                    ("on_shutdown", "only"),
                ]
                .into_iter()
                .map(|(name, value)| (Key::from(name), Value::from(value)))
                .collect::<PhpArray>(),
            );
        for (type_, suffix) in [
            (SERIALIZER_INTERFACE, "serializer"),
            (NORMALIZER_INTERFACE, "normalizer"),
            (DENORMALIZER_INTERFACE, "denormalizer"),
        ] {
            container.register_alias_for_argument(
                &serializer_id,
                type_,
                Some(&format!("{serializer_name}.{suffix}")),
                Some(&serializer_name),
            )?;
        }

        configure_serializer(
            container,
            &serializer_id,
            normalizers,
            encoders,
            &serializer_name,
        )?;

        if debug {
            let debug_id = format!("debug.{serializer_id}");
            let definition = container.register_child(&debug_id, "debug.serializer")?;
            definition.set_decorated_service(
                Some(&serializer_id),
                None,
                0,
                InvalidBehavior::Exception,
            )?;
            definition
                .replace_argument(0, Value::from(Reference::new(format!("{debug_id}.inner"))))?;
            definition.replace_argument(2, Value::from(serializer_name.as_str()))?;
        }
    }

    let mut parameter = PhpArray::new();
    parameter.insert(
        Key::from("circular_reference_handler"),
        circular_reference_handler.map_or(Value::Null, Value::from),
    );
    parameter.insert(
        Key::from("max_depth_handler"),
        max_depth_handler.map_or(Value::Null, Value::from),
    );
    parameter.insert(
        Key::from("named_serializers"),
        Value::Array(nested_normalizers),
    );
    container.set_parameter(".serializer.nested_normalizers", Value::Array(parameter))
}

/// `buildChildNameConverterDefinition($container, $nameConverter)`.
fn build_child_name_converter_definition(
    container: &mut ContainerBuilder,
    name_converter: Option<&str>,
) -> Result<String> {
    let child_id = format!(
        "{NAME_CONVERTER_METADATA_AWARE_ID}.{}",
        ContainerBuilder::hash(&name_converter.map_or(Value::Null, Value::from))
    );

    if !container.has_definition(&child_id) {
        let child_definition = container.register_child(
            &child_id,
            &format!("{NAME_CONVERTER_METADATA_AWARE_ID}.abstract"),
        )?;
        if let Some(name_converter) = name_converter {
            child_definition.add_argument(Value::from(Reference::new(name_converter)));
        }
    }

    Ok(child_id)
}

/// `buildChildDefinitions($container, $serializerName, $services, $config, $children)`.
fn build_child_definitions(
    container: &mut ContainerBuilder,
    serializer_name: &str,
    services: &PhpArray,
    name_converter: &str,
    children: &mut Vec<(String, String)>,
) -> Result<PhpArray> {
    let mut result = services.clone();
    for (key, id) in services.iter() {
        let child = build_child_definition(
            container,
            serializer_name,
            &id_of(id),
            name_converter,
            children,
        )?;
        result.insert(key.clone(), Value::from(Reference::new(child)));
    }
    Ok(result)
}

/// `buildChildDefinition($container, $serializerName, $id, $config, $children)`.
fn build_child_definition(
    container: &mut ContainerBuilder,
    serializer_name: &str,
    id: &str,
    name_converter: &str,
    children: &mut Vec<(String, String)>,
) -> Result<String> {
    if let Some((_, child)) = children.iter().find(|(parent, _)| parent == id) {
        return Ok(child.clone());
    }

    let child_id = format!("{id}.{serializer_name}");
    children.push((id.to_owned(), child_id.clone()));

    let arguments = resolve_arguments(container, id)?;
    let reset_tags = container.get_definition(id)?.tag("kernel.reset");
    let definition = container.register_child(&child_id, id)?;

    for attributes in reset_tags.values() {
        definition.add_tag("kernel.reset", as_array(attributes));
    }

    for (index, argument) in arguments.iter() {
        let Some(reference) = Reference::from_value(argument) else {
            continue;
        };

        if reference.id() == NAME_CONVERTER_METADATA_AWARE_ID {
            let index = match index {
                Key::Int(i) => Index::Int(*i),
                Key::Str(s) => Index::Str(s.to_string_lossy().into_owned()),
            };
            definition.replace_argument(index, Value::from(Reference::new(name_converter)))?;
        }
    }

    Ok(child_id)
}

/// `resolveArguments($container, $id)`.
fn resolve_arguments(container: &ContainerBuilder, id: &str) -> Result<PhpArray> {
    let mut arguments = PhpArray::new();

    for definition in get_definition_and_parents(container, id)?.iter().rev() {
        if !definition.is_child() {
            arguments = definition.arguments();
            continue;
        }

        for (index, argument) in definition.arguments().iter() {
            match index {
                Key::Int(_) => {
                    // An array has fewer than `i64::MAX` elements.
                    let _ = arguments.push(argument.clone());
                }
                Key::Str(name) => {
                    let name = name.to_string_lossy();
                    match name.strip_prefix("index_") {
                        Some(position) => {
                            let position = php2rs_compatibility_tools::value::ops::to_int(
                                &Value::from(position),
                            );
                            arguments.insert(Key::Int(position), argument.clone());
                        }
                        None => arguments.insert(index.clone(), argument.clone()),
                    }
                }
            }
        }
    }

    Ok(arguments)
}

/// `resolveClass($container, $id)`.
fn resolve_class(container: &ContainerBuilder, id: &str) -> Result<Option<String>> {
    Ok(get_definition_and_parents(container, id)?
        .iter()
        .find_map(Definition::class))
}

/// `getDefinitionAndParents($container, $id)`: the definition, then its
/// parents.
fn get_definition_and_parents(container: &ContainerBuilder, id: &str) -> Result<Vec<Definition>> {
    let mut ids = vec![id.to_owned()];
    let mut definition = container.get_definition(id)?;
    let mut definitions = vec![definition.clone()];

    while let Some(parent) = definition.parent() {
        if !container.has(&parent) || ids.contains(&parent) {
            break;
        }
        definition = container.find_definition(&parent)?;
        ids.push(parent);
        definitions.push(definition.clone());
    }

    Ok(definitions)
}
