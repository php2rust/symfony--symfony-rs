//! Port of `JsonSchemaBundle.php`: the JSON Schema generator
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema JsonSchemaBundle.php

mod json_schema_config;
pub mod services;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, import};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Result};

use self::services::{
    CLASS_SCHEMA_RESOLVER_INTERFACE, DEFINITION_PROCESSOR_INTERFACE,
    PROPERTY_SCHEMA_ENRICHER_INTERFACE, PROPERTY_SCHEMA_PROVIDER_INTERFACE,
};
use crate::dependency_injection::SerializerDefaultContextPass;

/// `JsonSchemaBundle::class`.
pub const JSON_SCHEMA_BUNDLE: &str = "Symfony\\Component\\JsonSchema\\JsonSchemaBundle";
const PROPERTY_INFO_BUNDLE: &str = "Symfony\\Component\\PropertyInfo\\PropertyInfoBundle";
const TYPE_INFO_BUNDLE: &str = "Symfony\\Component\\TypeInfo\\TypeInfoBundle";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/json-schema",
    class_file: "JsonSchemaBundle.php",
    configs: &[(
        "Resources/config/json_schema.php",
        json_schema_config::configure,
    )],
};

/// `class JsonSchemaBundle extends AbstractBundle`: the subclass's methods;
/// [`JsonSchemaBundle::bundle`] is `new JsonSchemaBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonSchemaBundle;

impl JsonSchemaBundle {
    /// `new JsonSchemaBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(JSON_SCHEMA_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(PROPERTY_INFO_BUNDLE, true),
            RequiredBundle::new(TYPE_INFO_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for JsonSchemaBundle {
    fn configure(
        &self,
        _definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for JsonSchemaBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        _config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        import(configurator, "Resources/config/json_schema.php")?;

        let mut container = lock(container);
        for (interface, tag) in [
            (
                CLASS_SCHEMA_RESOLVER_INTERFACE,
                "json_schema.class_schema_resolver",
            ),
            (
                PROPERTY_SCHEMA_PROVIDER_INTERFACE,
                "json_schema.property_schema_provider",
            ),
            (
                PROPERTY_SCHEMA_ENRICHER_INTERFACE,
                "json_schema.property_schema_enricher",
            ),
            (
                DEFINITION_PROCESSOR_INTERFACE,
                "json_schema.definition_processor",
            ),
        ] {
            container
                .register_for_autoconfiguration(interface)
                .add_tag(tag, PhpArray::new());
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for JsonSchemaBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        // before SerializerPass, which removes the "serializer.default_context" parameter
        container.add_compiler_pass(
            Pass::new(SerializerDefaultContextPass),
            PassType::BeforeOptimization,
            1,
        )?;
        Ok(())
    }
}
