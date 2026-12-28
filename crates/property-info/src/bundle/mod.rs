//! Port of `PropertyInfoBundle.php`: the property info extractors, their cache and its warmer
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info PropertyInfoBundle.php

mod property_info_config;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, config, import};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference, Result};

use crate::dependency_injection::doc_block_extractor_object::{
    PHP_DOC_EXTRACTOR, PHP_STAN_EXTRACTOR,
};
use crate::dependency_injection::{
    PropertyInfoConstructorPass, PropertyInfoPass, RemovePropertyInfoCachePass,
};

/// `PropertyInfoBundle::class`.
pub const PROPERTY_INFO_BUNDLE: &str = "Symfony\\Component\\PropertyInfo\\PropertyInfoBundle";
const PHP_DOC_PARSER: &str = "PHPStan\\PhpDocParser\\Parser\\PhpDocParser";
const CONTEXT_FACTORY: &str = "phpDocumentor\\Reflection\\Types\\ContextFactory";
const DOC_BLOCK_FACTORY_INTERFACE: &str = "phpDocumentor\\Reflection\\DocBlockFactoryInterface";
const PARENTS: &[&str] = &["symfony/framework-bundle", "symfony/property-info"];

/// The interfaces whose services get a tag.
const AUTOCONFIGURED: &[(&str, &str)] = &[
    (
        "Symfony\\Component\\PropertyInfo\\PropertyListExtractorInterface",
        "property_info.list_extractor",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface",
        "property_info.type_extractor",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\Extractor\\ConstructorArgumentTypeExtractorInterface",
        "property_info.constructor_extractor",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\PropertyDescriptionExtractorInterface",
        "property_info.description_extractor",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\PropertyAccessExtractorInterface",
        "property_info.access_extractor",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\PropertyInitializableExtractorInterface",
        "property_info.initializable_extractor",
    ),
];

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/property-info",
    class_file: "PropertyInfoBundle.php",
    configs: &[(
        "Resources/config/property_info.php",
        property_info_config::configure,
    )],
};

/// `class PropertyInfoBundle extends AbstractBundle`: the subclass's methods;
/// [`PropertyInfoBundle::bundle`] is `new PropertyInfoBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PropertyInfoBundle;

impl PropertyInfoBundle {
    /// `new PropertyInfoBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(PROPERTY_INFO_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for PropertyInfoBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
            .root_node()
            .info("Property info configuration")
            .can_be_disabled(None)?
            .children()
            .boolean_node("with_constructor_extractor")?
            .resolves_at_compile_time(true)
            .info("Registers the constructor extractor.")
            .default_true()?
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for PropertyInfoBundle {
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

        import(configurator, "Resources/config/property_info.php")?;

        let mut container = lock(container);
        for (interface, tag) in AUTOCONFIGURED {
            container
                .register_for_autoconfiguration(interface)
                .add_tag(tag, PhpArray::new());
        }

        if !config::truthy(config, "with_constructor_extractor") {
            container.remove_definition("property_info.constructor_extractor");
        }

        if container.will_be_available("phpstan/phpdoc-parser", PHP_DOC_PARSER, PARENTS)
            && container.will_be_available("phpdocumentor/type-resolver", CONTEXT_FACTORY, PARENTS)
        {
            let service = |id: &str| Reference::with_behavior(id, InvalidBehavior::Null);
            container
                .register("property_info.phpstan_extractor", Some(PHP_STAN_EXTRACTOR))?
                .set_arguments(php_array![
                    "$stringTypeResolver" => service("type_info.resolver.string"),
                    "$typeContextFactory" => service("type_info.type_context_factory"),
                ])
                .add_tag(
                    "property_info.type_extractor",
                    php_array!["priority" => -1000],
                )
                .add_tag(
                    "property_info.constructor_extractor",
                    php_array!["priority" => -1000],
                );
        }

        if container.will_be_available(
            "phpdocumentor/reflection-docblock",
            DOC_BLOCK_FACTORY_INTERFACE,
            PARENTS,
        ) {
            container
                .register("property_info.php_doc_extractor", Some(PHP_DOC_EXTRACTOR))?
                .add_tag(
                    "property_info.description_extractor",
                    php_array!["priority" => -1000],
                )
                .add_tag(
                    "property_info.type_extractor",
                    php_array!["priority" => -1001],
                )
                .add_tag(
                    "property_info.constructor_extractor",
                    php_array!["priority" => -1001],
                );
        }

        if container.get_parameter("kernel.debug")?.is_truthy() {
            for id in [
                "property_info.cache",
                "property_info.cache.adapter",
                "property_info.cache_warmer",
            ] {
                container.remove_definition(id);
            }
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for PropertyInfoBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        for pass in [
            Pass::new(PropertyInfoPass::new()),
            Pass::new(PropertyInfoConstructorPass::new()),
            Pass::new(RemovePropertyInfoCachePass::new()),
        ] {
            container.add_compiler_pass(pass, PassType::BeforeOptimization, 0)?;
        }
        Ok(())
    }
}
