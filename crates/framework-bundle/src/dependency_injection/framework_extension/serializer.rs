//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerSerializerConfiguration()` and `registerJsonStreamerConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::{
    BoundArgument, IteratorArgument, SERVICE_BINDING, ServiceLocatorArgument,
};
use symfony_dependency_injection::container_builder::{
    AttributeConfiguratorReflector, TrackContents,
};
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Reference, Result};

use super::autoconfiguration::{configurator, property};
use super::php::{get, string, truthy};
use super::validation::{
    MAPPING_FILE_PATTERN, is_dir, register_mapping_files_from_config,
    register_mapping_files_from_dir,
};
use super::{Ctx, FrameworkExtension};

const YAML: &str = "Symfony\\Component\\Yaml\\Yaml";
const HEADERS: &str = "Symfony\\Component\\Mime\\Header\\Headers";
const YAML_FILE_LOADER: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\YamlFileLoader";
const XML_FILE_LOADER: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\XmlFileLoader";
const EXTENDS_SERIALIZATION_FOR: &str =
    "Symfony\\Component\\Serializer\\Attribute\\ExtendsSerializationFor";
const JSON_STREAM_WRITER: &str = "Symfony\\Component\\JsonStreamer\\JsonStreamWriter";
const PROPERTY_METADATA: &str = "Symfony\\Component\\JsonStreamer\\Mapping\\PropertyMetadata";
const PROPERTY_VALUE_TRANSFORMER_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\PropertyValueTransformerInterface";
const VALUE_OBJECT_TRANSFORMER_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\Transformer\\ValueObjectTransformerInterface";
const VALUE_TRANSFORMER_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\ValueTransformer\\ValueTransformerInterface";

/// `SerializerMapping\X::class`: `Symfony\Component\Serializer\Attribute\X`.
fn mapping(name: &str) -> String {
    format!("Symfony\\Component\\Serializer\\Attribute\\{name}")
}

/// `$value ?? $default`.
fn or(value: &Value, default: Value) -> Value {
    match value {
        Value::Null => default,
        other => other.clone(),
    }
}

/// The reflector types of a closure's third parameter.
fn reflectors(types: &[&str]) -> AttributeConfiguratorReflector {
    AttributeConfiguratorReflector::Typed(types.iter().map(|t| (*t).to_owned()).collect())
}

impl FrameworkExtension {
    /// `registerSerializerConfiguration($config, $container, $loader)`.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    pub(super) fn register_serializer_configuration(
        &self,
        config: &Value,
        ctx: &Ctx,
    ) -> Result<()> {
        let config_array = config.as_array().cloned().unwrap_or_default();
        ctx.load("serializer.php")?;

        let property_access = self.is_initialized_config_enabled("property_access")?;
        let translator = self.read_config_enabled("translator", ctx, config)?;
        let debug = ctx.debug()?;

        let mut c = ctx.c();
        let chain_loader = c.get_definition("serializer.mapping.chain_loader")?;

        if !property_access {
            c.remove_alias("serializer.property_accessor");
            c.remove_definition("serializer.normalizer.object");
        }

        if !ctx.classes.class_exists(YAML) {
            c.remove_definition("serializer.encoder.yaml");
        }

        if !property_access {
            c.remove_definition("serializer.denormalizer.unwrapping");
        }

        if !ctx.classes.class_exists(HEADERS) {
            c.remove_definition("serializer.normalizer.mime_message");
        }

        if !translator {
            c.remove_definition("serializer.normalizer.translatable");
        }

        let attributes_enabled = truthy(&config_array, "enable_attributes");

        // attribute metadata is read from the classes at runtime, so it cannot be cached in debug
        // mode; metadata read from mapping files can be, because the container is rebuilt when one
        // of these files changes, which clears the pool the metadata is stored in
        let cache_metadata = !attributes_enabled || !debug;
        let mapping_dir_pattern = TrackContents::Pattern(
            if cache_metadata {
                MAPPING_FILE_PATTERN
            } else {
                "/^$/"
            }
            .to_owned(),
        );
        let track = if cache_metadata {
            TrackContents::Yes
        } else {
            TrackContents::No
        };

        if !cache_metadata {
            c.remove_definition("serializer.mapping.cache_class_metadata_factory");
        } else if debug {
            // the PHP file behind "serializer.mapping.cache.symfony" is written by an optional cache
            // warmer, which does not run when the container is rebuilt while handling a request
            c.get_definition("serializer.mapping.cache_class_metadata_factory")?
                .replace_argument(1, Reference::new("cache.serializer"))?;
        }

        let mut serializer_loaders: Vec<Value> = Vec::new();

        // When attributes are disabled, it means from runtime-discovery only; autoconfiguration should still happen.
        // And when runtime-discovery of attributes is enabled, we can skip compile-time autoconfiguration in debug mode.
        if !attributes_enabled || !debug {
            // The $reflector argument hints at where the attribute could be used
            for (names, types) in [
                (
                    &["Context", "Groups"][..],
                    &["ReflectionClass", "ReflectionMethod", "ReflectionProperty"][..],
                ),
                (
                    &["Ignore", "MaxDepth", "SerializedName", "SerializedPath"][..],
                    &["ReflectionMethod", "ReflectionProperty"][..],
                ),
            ] {
                let tag = configurator(|definition, _, _| {
                    definition.add_tag("serializer.attribute_metadata", PhpArray::new());
                    Ok(())
                });
                for name in names {
                    c.register_attribute_for_autoconfiguration_with_reflector(
                        &mapping(name),
                        tag.clone(),
                        reflectors(types),
                    );
                }
            }

            c.register_attribute_for_autoconfiguration(
                &mapping("DiscriminatorMap"),
                configurator(|definition, _, _| {
                    definition.add_tag("serializer.attribute_metadata", PhpArray::new());
                    Ok(())
                }),
            );
        }

        serializer_loaders.push(Reference::new("serializer.mapping.attribute_loader").into());

        c.get_definition("serializer.mapping.attribute_loader")?
            .replace_argument(
                0,
                or(get(&config_array, "enable_attributes"), Value::Bool(false)),
            )?;

        // mapping files are collected from the filesystem as literals and handed back to the container
        let mut file_recorder = |c: &ContainerBuilder, extension: &str, path: &str| {
            let class = if matches!(extension, "yaml" | "yml") {
                YAML_FILE_LOADER
            } else {
                XML_FILE_LOADER
            };
            let path = c.get_parameter_bag().escape_value(&Value::from(path));
            serializer_loaders.push(Definition::new(Some(class), php_array![path]).into());
        };

        let bundles = c.get_parameter("kernel.bundles_metadata")?;
        for bundle in bundles
            .as_array()
            .map(PhpArray::values)
            .into_iter()
            .flatten()
        {
            let bundle_path = string(
                &c.get_parameter_bag()
                    .unescape_value(super::php::at(bundle, "path")),
            );
            let resources = format!("{bundle_path}/Resources/config");
            let config_dir = if is_dir(&resources) {
                resources
            } else {
                format!("{bundle_path}/config")
            };

            let file = format!("{config_dir}/serialization.xml");
            if c.file_exists(&file, &track)? {
                file_recorder(&c, "xml", &file);
            }

            for name in ["serialization.yaml", "serialization.yml"] {
                let file = format!("{config_dir}/{name}");
                if c.file_exists(&file, &track)? {
                    file_recorder(&c, "yml", &file);
                    break;
                }
            }

            let dir = format!("{config_dir}/serialization");
            if c.file_exists(&dir, &mapping_dir_pattern)? {
                register_mapping_files_from_dir(&c, &dir, &mut file_recorder)?;
            }
        }

        let project_dir = string(
            &c.get_parameter_bag()
                .unescape_value(&c.get_parameter("kernel.project_dir")?),
        );
        let dir = format!("{project_dir}/config/serializer");
        if c.file_exists(&dir, &mapping_dir_pattern)? {
            register_mapping_files_from_dir(&c, &dir, &mut file_recorder)?;
        }

        register_mapping_files_from_config(
            &mut c,
            &config_array,
            &mut file_recorder,
            cache_metadata,
        )?;

        let serializer_loaders = Value::Array(PhpArray::list(serializer_loaders));
        chain_loader.replace_argument(0, serializer_loaders.clone())?;
        c.get_definition("serializer.mapping.cache_warmer")?
            .replace_argument(0, serializer_loaders)?;

        if truthy(&config_array, "name_converter") {
            let name_converter = get(&config_array, "name_converter").clone();
            c.set_parameter(".serializer.name_converter", name_converter.clone())?;
            c.get_definition("serializer.name_converter.metadata_aware")?
                .set_argument(1, Reference::new(string(&name_converter)));
        }

        // $config['default_context'] ?? []
        let default_context = or(
            get(&config_array, "default_context"),
            Value::Array(PhpArray::new()),
        );

        if default_context.is_truthy() {
            c.set_parameter("serializer.default_context", default_context.clone())?;
        }

        if truthy(&config_array, "circular_reference_handler") {
            c.set_parameter(
                ".serializer.circular_reference_handler",
                get(&config_array, "circular_reference_handler").clone(),
            )?;
        }

        if truthy(&config_array, "max_depth_handler") {
            c.set_parameter(
                ".serializer.max_depth_handler",
                get(&config_array, "max_depth_handler").clone(),
            )?;
        }

        c.get_definition("serializer.normalizer.property")?.set_bindings(&php_array![
            "array $defaultContext" => BoundArgument::new(default_context, false, SERVICE_BINDING, None).to_value()
        ]);

        c.set_parameter(
            ".serializer.named_serializers",
            or(
                get(&config_array, "named_serializers"),
                Value::Array(PhpArray::new()),
            ),
        )?;

        let registry = ctx.classes.clone();
        c.register_attribute_for_autoconfiguration(
            EXTENDS_SERIALIZATION_FOR,
            configurator(move |definition, attribute, _| {
                definition
                    .add_tag(
                        "serializer.attribute_metadata",
                        php_array!["for" => property(&registry, attribute, "class")?],
                    )
                    .add_tag(
                        "container.excluded",
                        php_array!["source" => "because it's a serializer metadata extension"],
                    );
                Ok(())
            }),
        );
        Ok(())
    }
}

/// `registerJsonStreamerConfiguration($config, $container, $loader)`.
pub(super) fn register_json_streamer_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
    let classes = &ctx.classes;
    if !classes.class_exists(JSON_STREAM_WRITER) {
        return Err(Error::logic(
            "JsonStreamer support cannot be enabled as the JsonStreamer component is not installed. Try running \"composer require symfony/json-streamer\".",
        ));
    }

    {
        let mut c = ctx.c();
        c.register_for_autoconfiguration(PROPERTY_VALUE_TRANSFORMER_INTERFACE)
            .add_tag("json_streamer.property_value_transformer", PhpArray::new());

        c.register_for_autoconfiguration(VALUE_OBJECT_TRANSFORMER_INTERFACE)
            .add_tag("json_streamer.value_object_transformer", PhpArray::new());
    }

    ctx.load("json_streamer.php")?;

    let mut c = ctx.c();
    c.set_parameter(
        ".json_streamer.default_options",
        get(config, "default_options").clone(),
    )?;
    c.set_parameter(
        ".json_streamer.stream_writers_dir",
        Value::from("%kernel.cache_dir%/json_streamer/stream_writer"),
    )?;
    c.set_parameter(
        ".json_streamer.stream_readers_dir",
        Value::from("%kernel.cache_dir%/json_streamer/stream_reader"),
    )?;

    // BC layer for "symfony/json-streamer" < 8.0
    if classes.method_exists(PROPERTY_METADATA, "getNativeToStreamValueTransformer") {
        c.get_definition("json_streamer.stream_writer")?
            .replace_argument(4, Value::Null)?;
        c.get_definition("json_streamer.stream_reader")?
            .replace_argument(4, Value::Null)?;
    }

    let property_value_transformers =
        classes.interface_exists(PROPERTY_VALUE_TRANSFORMER_INTERFACE);

    // BC layer for "symfony/json-streamer" < 8.1
    if !property_value_transformers {
        c.register_for_autoconfiguration(VALUE_TRANSFORMER_INTERFACE)
            .add_tag("json_streamer.value_transformer", PhpArray::new());

        let value_transformers: Value =
            ServiceLocatorArgument::from_tagged(IteratorArgument::tagged(
                "json_streamer.value_transformer",
                None,
                true,
                Vec::new(),
                true,
            ))
            .into();

        for (id, index) in [
            ("json_streamer.stream_writer", 0),
            ("json_streamer.stream_reader", 0),
            (".json_streamer.write.property_metadata_loader.attribute", 1),
            (".json_streamer.read.property_metadata_loader.attribute", 1),
            (".json_streamer.cache_warmer.streamer", 7),
        ] {
            c.get_definition(id)?
                .replace_argument(index, value_transformers.clone())?;
        }

        c.remove_definition(".json_streamer.value_object_transformer.date_time");
    }

    // FC layer for "symfony/json-streamer" >= 8.1
    if property_value_transformers {
        c.remove_definition(".json_streamer.read.property_metadata_loader.date_time");
        c.remove_definition(".json_streamer.write.property_metadata_loader.date_time");
        c.get_definition("json_streamer.value_transformer.date_time_to_string")?
            .clear_tag("json_streamer.value_transformer");
        c.get_definition("json_streamer.value_transformer.string_to_date_time")?
            .clear_tag("json_streamer.value_transformer");
    }
    Ok(())
}
