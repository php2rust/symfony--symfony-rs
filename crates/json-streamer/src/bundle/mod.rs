//! Port of `JsonStreamerBundle.php`: the stream writer and reader, their transformers and the cache warmer
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer JsonStreamerBundle.php

mod json_streamer;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, config, import};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, Reflector};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};
use symfony_type_info::bundle::TYPE_INFO_BUNDLE;

use crate::attribute::{JsonStreamable, json_streamable};
use crate::dependency_injection::{
    CheckTypeInfoPass, DeprecateValueTransformerTagPass, PROPERTY_VALUE_TRANSFORMER_INTERFACE,
    StreamablePass, TransformerPass, VALUE_OBJECT_TRANSFORMER_INTERFACE,
};

/// `JsonStreamerBundle::class`.
pub const JSON_STREAMER_BUNDLE: &str = "Symfony\\Component\\JsonStreamer\\JsonStreamerBundle";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/json-streamer",
    class_file: "JsonStreamerBundle.php",
    configs: &[(
        "Resources/config/json_streamer.php",
        json_streamer::configure,
    )],
};

/// `class JsonStreamerBundle extends AbstractBundle`: the subclass's methods;
/// [`JsonStreamerBundle::bundle`] is `new JsonStreamerBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonStreamerBundle;

impl JsonStreamerBundle {
    /// `new JsonStreamerBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(JSON_STREAMER_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(TYPE_INFO_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for JsonStreamerBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
    .root_node()
    .can_be_disabled(None)?
    .children()
    .array_node("default_options", None)?
    .add_defaults_if_not_set()
    .ignore_extra_keys(false)
    .children()
    .boolean_node("include_null_properties")?
    .info("Encode the properties with null value")
    .default_false()?
    .end()
    .string_node("cache_variant")?
    .info("Partition the generated code cache, for property metadata loaders producing several payload shapes")
    .validate()
    .if_true_with(is_invalid_variant)
    .then_invalid("The \"cache_variant\" option must match \"[a-zA-Z0-9_-]+\", %s given.")
    .end()?
    .end()
    .end()
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for JsonStreamerBundle {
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

        import(configurator, "Resources/config/json_streamer.php")?;

        let mut container = lock(container);
        container.set_parameter(
            ".json_streamer.default_options",
            config::get(config, "default_options").clone(),
        )?;
        container.set_parameter(
            ".json_streamer.stream_writers_dir",
            Value::from("%kernel.cache_dir%/json_streamer/stream_writer"),
        )?;
        container.set_parameter(
            ".json_streamer.stream_readers_dir",
            Value::from("%kernel.cache_dir%/json_streamer/stream_reader"),
        )?;

        container
            .register_for_autoconfiguration(PROPERTY_VALUE_TRANSFORMER_INTERFACE)
            .add_tag("json_streamer.property_value_transformer", PhpArray::new());
        container
            .register_for_autoconfiguration(VALUE_OBJECT_TRANSFORMER_INTERFACE)
            .add_tag("json_streamer.value_object_transformer", PhpArray::new());

        container.register_attribute_for_autoconfiguration(
            json_streamable::CLASS,
            Arc::new(
                |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                    let attribute = JsonStreamable::from_arguments(&attribute.arguments);
                    definition
                        .add_tag(
                            "json_streamer.streamable",
                            php_array![
                                "object" => attribute.as_object,
                                "list" => attribute.as_list,
                            ],
                        )
                        .add_tag(
                            "container.excluded",
                            php_array!["source" => "because it's a streamable JSON"],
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

impl AbstractBundleSubclass for JsonStreamerBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        let before = PassType::BeforeOptimization;
        container.add_compiler_pass(Pass::new(CheckTypeInfoPass::new()), before, 0)?;
        container.add_compiler_pass(
            Pass::new(DeprecateValueTransformerTagPass::new()),
            before,
            0,
        )?;
        container.add_compiler_pass(Pass::new(StreamablePass::new()), before, 0)?;
        container.add_compiler_pass(Pass::new(TransformerPass::new()), before, 0)?;
        Ok(())
    }
}

/// `'' !== $v && !preg_match('/^[a-zA-Z0-9_-]++$/D', $v)`.
fn is_invalid_variant(value: &Value) -> bool {
    let Value::String(value) = value else {
        return false;
    };
    !value
        .as_bytes()
        .iter()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}
