//! Port of `SerializerBundle.php`: the serializer, its named serializers, their normalizers, encoders and metadata
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer SerializerBundle.php

mod serializer_config;
mod serializer_debug;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::{ArrayNodeDefinition, NodeBuilder};
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::argument::{BoundArgument, SERVICE_BINDING};
use symfony_dependency_injection::bundle_support::{
    BundleFiles, Classes, attribute_argument, config, import, mapping_files, tree,
};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, Reflector};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::AttributeConfiguratorReflector;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Parameter, Reference, Result,
};

use crate::dependency_injection::service_objects::SHARED_CLASS_METADATA_FACTORY;
use crate::dependency_injection::{
    AttributeMetadataPass, NamedSerializerNestedNormalizersPass, RemoveMissingDependenciesPass,
    SerializerPass,
};
#[cfg(any(feature = "yaml", feature = "xml-mapping"))]
use crate::mapping::loader::LoaderInterface;

/// `SerializerBundle::class`.
pub const SERIALIZER_BUNDLE: &str = "Symfony\\Component\\Serializer\\SerializerBundle";

const JSON_PARSER: &str = "Seld\\JsonLint\\JsonParser";
const YAML: &str = "Symfony\\Component\\Yaml\\Yaml";
const HEADERS: &str = "Symfony\\Component\\Mime\\Header\\Headers";
const YAML_FILE_LOADER: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\YamlFileLoader";
const XML_FILE_LOADER: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\XmlFileLoader";
const DISCRIMINATOR_MAP_TYPE: &str =
    "Symfony\\Component\\Serializer\\Attribute\\DiscriminatorMapType";
const EXTENDS_SERIALIZATION_FOR: &str =
    "Symfony\\Component\\Serializer\\Attribute\\ExtendsSerializationFor";
/// `JsonDecode::DETAILED_ERROR_MESSAGES`.
const DETAILED_ERROR_MESSAGES: &str = "json_decode_detailed_errors";
const ATTRIBUTE_METADATA_TAG: &str = "serializer.attribute_metadata";

/// The tags of the interfaces.
const AUTOCONFIGURED: [(&str, &str); 4] = [
    (
        "Symfony\\Component\\Serializer\\Encoder\\EncoderInterface",
        "serializer.encoder",
    ),
    (
        "Symfony\\Component\\Serializer\\Encoder\\DecoderInterface",
        "serializer.encoder",
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface",
        "serializer.normalizer",
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface",
        "serializer.normalizer",
    ),
];

/// The attributes that give a class the tag, with the reflectors of the
/// configurator's `$reflector` argument, which hints at where the
/// attribute could be used.
const METADATA_ATTRIBUTES: [(&str, &[&str]); 7] = [
    (
        "Context",
        &["ReflectionClass", "ReflectionMethod", "ReflectionProperty"],
    ),
    (
        "Groups",
        &["ReflectionClass", "ReflectionMethod", "ReflectionProperty"],
    ),
    ("Ignore", &["ReflectionMethod", "ReflectionProperty"]),
    ("MaxDepth", &["ReflectionMethod", "ReflectionProperty"]),
    (
        "SerializedName",
        &["ReflectionMethod", "ReflectionProperty"],
    ),
    (
        "SerializedPath",
        &["ReflectionMethod", "ReflectionProperty"],
    ),
    ("DiscriminatorMap", &[]),
];

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/serializer",
    class_file: "SerializerBundle.php",
    configs: &[
        (
            "Resources/config/serializer.php",
            serializer_config::configure,
        ),
        (
            "Resources/config/serializer_debug.php",
            serializer_debug::configure,
        ),
    ],
};

/// `class SerializerBundle extends AbstractBundle`: the subclass's methods;
/// [`SerializerBundle::bundle`] is `new SerializerBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SerializerBundle;

impl SerializerBundle {
    /// `new SerializerBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(SERIALIZER_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for SerializerBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
            .root_node()
            .can_be_disabled(None)?
            .children()
            .boolean_node("enable_attributes")?
            .resolves_at_compile_time(true)
            .default_true()?
            .end()
            .scalar_node("name_converter")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("circular_reference_handler")?
            .resolves_at_compile_time(true)
            .end()
            .scalar_node("max_depth_handler")?
            .resolves_at_compile_time(true)
            .end()
            .array_node("mapping", None)?
            .add_defaults_if_not_set()
            .children()
            .array_node("paths", Some("path"))?
            .resolves_at_compile_time(true)
            .prototype("scalar")?
            .end()
            .end()
            .end()
            .end()
            .append(&default_context_node()?)
            .array_node("named_serializers", Some("named_serializer"))?
            .normalize_keys(false)
            .use_attribute_as_key("name", true)
            .array_prototype()?
            .children()
            .scalar_node("name_converter")?
            .resolves_at_compile_time(true)
            .end()
            .append(&default_context_node()?)
            .boolean_node("include_built_in_normalizers")?
            .resolves_at_compile_time(true)
            .info("Whether to include the built-in normalizers")
            .default_true()?
            .end()
            .boolean_node("include_built_in_encoders")?
            .resolves_at_compile_time(true)
            .info("Whether to include the built-in encoders")
            .default_true()?
            .end()
            .end()
            .end()
            .validate()
            .if_true_with(|v| tree::isset(v, "default"))
            .then_invalid("\"default\" is a reserved name.")
            .end()?
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for SerializerBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        import(configurator, "Resources/config/serializer.php")?;
        import(configurator, "Resources/config/serializer_debug.php")?;

        let mut container = lock(container);
        let container = &mut *container;
        for (interface, tag) in AUTOCONFIGURED {
            container
                .register_for_autoconfiguration(interface)
                .add_tag(tag, PhpArray::new());
        }

        let debug = container.get_parameter("kernel.debug")?.is_truthy();
        let classes = Classes(container.class_registry());

        // carried over from the configuration tree, which cannot read kernel.debug
        let mut config = config.clone();
        if debug && classes.class_exists(JSON_PARSER) {
            detail_error_messages(&mut config);
        }

        if !classes.class_exists(YAML) {
            container.remove_definition("serializer.encoder.yaml");
        }
        if !classes.class_exists(HEADERS) {
            container.remove_definition("serializer.normalizer.mime_message");
        }

        let attributes_enabled = config::truthy(&config, "enable_attributes");
        configure_metadata_factories(container, attributes_enabled)?;
        // When attributes are disabled, it means from runtime-discovery only; autoconfiguration should still happen.
        // And when runtime-discovery of attributes is enabled, we can skip compile-time autoconfiguration in debug mode.
        if !attributes_enabled || !debug {
            tag_attribute_metadata(container);
        }
        container.register_attribute_for_autoconfiguration(
            DISCRIMINATOR_MAP_TYPE,
            Arc::new(
                |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                    definition.add_tag(
                        ATTRIBUTE_METADATA_TAG,
                        php_array![
                            "for" => attribute_value(attribute, 1, "class"),
                            "type" => attribute_value(attribute, 0, "type"),
                            "discriminator_map_type" => true,
                        ],
                    );
                    Ok(())
                },
            ),
        );

        register_loaders(container, &config, attributes_enabled)?;
        set_name_converter(container, &config, debug)?;
        set_contexts(container, &config)?;

        container.register_attribute_for_autoconfiguration(
            EXTENDS_SERIALIZATION_FOR,
            Arc::new(
                |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                    definition
                        .add_tag(
                            ATTRIBUTE_METADATA_TAG,
                            php_array!["for" => attribute_value(attribute, 0, "class")],
                        )
                        .add_tag(
                            "container.excluded",
                            php_array!["source" => "because it's a serializer metadata extension"],
                        );
                    Ok(())
                },
            ),
        );
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for SerializerBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        // must run first so that SerializerPass does not wire what it removes
        let before = PassType::BeforeOptimization;
        container.add_compiler_pass(Pass::new(RemoveMissingDependenciesPass::new()), before, 0)?;
        container.add_compiler_pass(Pass::new(SerializerPass::new()), before, 0)?;
        container.add_compiler_pass(
            Pass::new(NamedSerializerNestedNormalizersPass::new()),
            PassType::BeforeRemoving,
            0,
        )?;
        container.add_compiler_pass(Pass::new(AttributeMetadataPass::new()), before, 0)?;
        Ok(())
    }
}

/// `$defaultContextNode()`: a `default_context` node.
fn default_context_node() -> std::result::Result<ArrayNodeDefinition<NodeBuilder>, ConfigError> {
    let node = NodeBuilder::new().array_node("default_context", None)?;
    node.use_attribute_as_key("key", true)
        .normalize_keys(false)
        .default_value(Value::Array(PhpArray::new()))?
        .prototype("variable")?
        .end();
    Ok(node)
}

/// `$attribute->$name`.
fn attribute_value(attribute: &AttributeMetadata, position: i64, name: &str) -> Value {
    attribute_argument(&attribute.arguments, position, name)
        .cloned()
        .unwrap_or_default()
}

/// `$config['default_context'] += [JsonDecode::DETAILED_ERROR_MESSAGES =>
/// true]`, for the serializer and for each named one.
fn detail_error_messages(config: &mut PhpArray) {
    fn detail(serializer: &mut PhpArray) {
        let mut context = config::array(serializer, "default_context");
        if !context.contains_key(&Key::from(DETAILED_ERROR_MESSAGES)) {
            context.insert(DETAILED_ERROR_MESSAGES, Value::Bool(true));
        }
        serializer.insert("default_context", Value::Array(context));
    }

    detail(config);
    let mut named_serializers = config::array(config, "named_serializers");
    let keys: Vec<Key> = named_serializers.keys().cloned().collect();
    for key in keys {
        if let Some(Value::Array(serializer)) = named_serializers.get(&key) {
            let mut serializer = serializer.clone();
            detail(&mut serializer);
            named_serializers.insert(key, Value::Array(serializer));
        }
    }
    config.insert("named_serializers", Value::Array(named_serializers));
}

/// The factory that caches the metadata and the one that shares it.
fn configure_metadata_factories(
    container: &mut ContainerBuilder,
    attributes_enabled: bool,
) -> Result<()> {
    let debug = container.get_parameter("kernel.debug")?.is_truthy();
    // attribute metadata is read from the classes at runtime, so it cannot be cached in debug
    // mode; metadata read from mapping files can be, because the container is rebuilt when one
    // of these files changes, which clears the pool the metadata is stored in
    if attributes_enabled && debug {
        container.remove_definition("serializer.mapping.cache_class_metadata_factory");
    } else if debug {
        // the PHP file behind "serializer.mapping.cache.symfony" is written by an optional cache
        // warmer, which does not run when the container is rebuilt while handling a request
        container
            .get_definition("serializer.mapping.cache_class_metadata_factory")?
            .replace_argument(1, Reference::new("cache.serializer"))?;
    }

    if !debug {
        // the containers created by kernel resets share the metadata they load, until the container is rebuilt
        container
            .register(
                "serializer.mapping.shared_class_metadata_factory",
                Some(SHARED_CLASS_METADATA_FACTORY),
            )?
            .set_decorated_service(
                Some("serializer.mapping.class_metadata_factory"),
                None,
                0,
                InvalidBehavior::Exception,
            )?
            .set_arguments(php_array![
                Reference::new(".inner"),
                Parameter::new("container.build_id")
            ]);
        container
            .get_definition("serializer")?
            .set_argument("$sharedCacheKey", Parameter::new("container.build_id"));
    }
    Ok(())
}

/// Classes that have an attribute of the serializer get the tag
/// `serializer.attribute_metadata`.
fn tag_attribute_metadata(container: &mut ContainerBuilder) {
    for (name, reflectors) in METADATA_ATTRIBUTES {
        let class = format!("Symfony\\Component\\Serializer\\Attribute\\{name}");
        let tag = Arc::new(
            |definition: &Definition, _: &AttributeMetadata, _: &Reflector| {
                definition.add_tag(ATTRIBUTE_METADATA_TAG, PhpArray::new());
                Ok(())
            },
        );
        if reflectors.is_empty() {
            container.register_attribute_for_autoconfiguration(&class, tag);
        } else {
            let reflectors = reflectors.iter().map(|name| (*name).to_owned()).collect();
            container.register_attribute_for_autoconfiguration_with_reflector(
                &class,
                tag,
                AttributeConfiguratorReflector::Typed(reflectors),
            );
        }
    }
}

/// `(new $class($path))->getMappedClasses()`; `None` for a file that
/// cannot be read now, or whose loader is not installed.
fn mapped_classes(is_yaml: bool, path: &str) -> Option<Vec<String>> {
    #[cfg(feature = "yaml")]
    if is_yaml {
        return crate::mapping::loader::YamlFileLoader::new(path)
            .ok()?
            .mapped_classes()?
            .ok();
    }
    #[cfg(feature = "xml-mapping")]
    if !is_yaml {
        return crate::mapping::loader::XmlFileLoader::new(path)
            .ok()?
            .mapped_classes()?
            .ok();
    }
    let _ = (is_yaml, path);
    None
}

/// The attribute loader and one loader for each mapping file.
fn register_loaders(
    container: &mut ContainerBuilder,
    config: &PhpArray,
    attributes_enabled: bool,
) -> Result<()> {
    let mut serializer_loaders: Vec<Value> =
        vec![Reference::new("serializer.mapping.attribute_loader").into()];
    container
        .get_definition("serializer.mapping.attribute_loader")?
        .replace_argument(0, attributes_enabled)?;

    let mut mapped = PhpArray::new();
    // mapping files are collected from the filesystem as literals and handed back to the container,
    // together with the classes they map, so that the chain can skip them for the other classes
    let mut file_recorder = |container: &ContainerBuilder, extension: &str, path: &str| {
        let is_yaml = matches!(extension, "yaml" | "yml");
        // a file that cannot be read now is read for every class, which reports the error when it is loaded
        if let Some(classes) = mapped_classes(is_yaml, path) {
            let position = i64::try_from(serializer_loaders.len()).unwrap_or(i64::MAX);
            mapped.insert(position, mapping_files::flipped(classes));
        }
        let class = if is_yaml {
            YAML_FILE_LOADER
        } else {
            XML_FILE_LOADER
        };
        let path = container
            .get_parameter_bag()
            .escape_value(&Value::from(path));
        serializer_loaders.push(Definition::new(Some(class), php_array![path]).into());
    };

    for config_dir in mapping_files::bundle_config_dirs(container)? {
        let file = format!("{config_dir}/serialization.xml");
        if mapping_files::file_exists(container, &file)? {
            file_recorder(container, "xml", &file);
        }
        for name in ["serialization.yaml", "serialization.yml"] {
            let file = format!("{config_dir}/{name}");
            if mapping_files::file_exists(container, &file)? {
                file_recorder(container, "yml", &file);
                break;
            }
        }
        let dir = format!("{config_dir}/serialization");
        mapping_files::from_tracked_dir(container, &dir, &mut file_recorder)?;
    }

    let dir = format!(
        "{}/config/serializer",
        mapping_files::project_dir(container)?
    );
    mapping_files::from_tracked_dir(container, &dir, &mut file_recorder)?;
    mapping_files::from_config(container, config, &mut file_recorder)?;

    let serializer_loaders = Value::Array(PhpArray::list(serializer_loaders));
    let chain_loader = container.get_definition("serializer.mapping.chain_loader")?;
    chain_loader.replace_argument(0, serializer_loaders.clone())?;
    chain_loader.replace_argument(1, Value::Array(mapped))?;
    container
        .get_definition("serializer.mapping.cache_warmer")?
        .replace_argument(0, serializer_loaders)?;
    Ok(())
}

/// The fallback of the name converter that reads the metadata.
fn set_name_converter(
    container: &mut ContainerBuilder,
    config: &PhpArray,
    debug: bool,
) -> Result<()> {
    let metadata_aware = container.get_definition("serializer.name_converter.metadata_aware")?;
    if config::truthy(config, "name_converter") {
        let name_converter = config::get(config, "name_converter").clone();
        metadata_aware.set_argument(1, Reference::new(config::string(&name_converter)));
        container.set_parameter(".serializer.name_converter", name_converter)?;
    }
    if !debug {
        // the converters created by kernel resets share the names they resolve, until the container is rebuilt
        metadata_aware.set_argument("$sharedCacheKey", Parameter::new("container.build_id"));
    }
    Ok(())
}

/// The parameters that `SerializerPass` reads.
fn set_contexts(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    let default_context = Value::Array(config::array(config, "default_context"));
    if default_context.is_truthy() {
        container.set_parameter("serializer.default_context", default_context.clone())?;
    }
    for handler in ["circular_reference_handler", "max_depth_handler"] {
        if config::truthy(config, handler) {
            container.set_parameter(
                &format!(".serializer.{handler}"),
                config::get(config, handler).clone(),
            )?;
        }
    }
    let binding = BoundArgument::new(default_context, false, SERVICE_BINDING, None).to_value();
    container
        .get_definition("serializer.normalizer.property")?
        .set_bindings(&php_array!["array $defaultContext" => binding]);
    container.set_parameter(
        ".serializer.named_serializers",
        Value::Array(config::array(config, "named_serializers")),
    )
}
