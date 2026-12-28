//! Port of `TypeInfoBundle.php`: the type resolvers and the type context factory
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info TypeInfoBundle.php

mod type_info_config;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::argument::ServiceLocatorArgument;
use symfony_dependency_injection::bundle_support::{BundleFiles, config, import};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{Error, Reference, Result};

/// `TypeInfoBundle::class`.
pub const TYPE_INFO_BUNDLE: &str = "Symfony\\Component\\TypeInfo\\TypeInfoBundle";
const PHP_DOC_AWARE_REFLECTION_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\PhpDocAwareReflectionTypeResolver";
const PHP_DOC_PARSER: &str = "PHPStan\\PhpDocParser\\Parser\\PhpDocParser";
const STRING_RESOLVER: &str = "type_info.resolver.string";
const STRING_TYPE_RESOLVER: &str = "Symfony\\Component\\TypeInfo\\TypeResolver\\StringTypeResolver";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/type-info",
    class_file: "TypeInfoBundle.php",
    configs: &[(
        "Resources/config/type_info.php",
        type_info_config::configure,
    )],
};

/// `class TypeInfoBundle extends AbstractBundle`: the subclass's methods;
/// [`TypeInfoBundle::bundle`] is `new TypeInfoBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypeInfoBundle;

impl TypeInfoBundle {
    /// `new TypeInfoBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(TYPE_INFO_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for TypeInfoBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
            .root_node()
            .can_be_disabled(None)?
            .children()
            .array_node("aliases", Some("alias"))?
            .info("Additional type aliases to be used during type context creation.")
            .default_value(Value::Array(PhpArray::new()))?
            .normalize_keys(false)
            .use_attribute_as_key("name", true)
            .scalar_prototype()?
            .end()
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for TypeInfoBundle {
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

        import(configurator, "Resources/config/type_info.php")?;

        let mut container = lock(container);
        if !container.will_be_available(
            "phpstan/phpdoc-parser",
            PHP_DOC_PARSER,
            &["symfony/framework-bundle", "symfony/type-info"],
        ) {
            return Ok(());
        }

        let aliases = config::get(config, "aliases").clone();
        container
            .register(STRING_RESOLVER, Some(STRING_TYPE_RESOLVER))?
            .set_arguments(php_array![Value::Null, Value::Null, aliases.clone()]);
        for kind in ["parameter", "property", "return"] {
            let resolver = format!("type_info.resolver.reflection_{kind}");
            container
                .register(
                    &format!("{resolver}.phpdoc_aware"),
                    Some(PHP_DOC_AWARE_REFLECTION_TYPE_RESOLVER),
                )?
                .set_arguments(php_array![
                    Reference::new(resolver),
                    Reference::new(STRING_RESOLVER),
                    Reference::new("type_info.type_context_factory"),
                ]);
        }

        let resolver = container.get_definition("type_info.resolver")?;
        let Some(locator) = ServiceLocatorArgument::from_value(&resolver.argument(0)?) else {
            return Err(Error::logic(
                "The first argument of \"type_info.resolver\" must be a service locator.",
            ));
        };
        let mut resolvers = php_array![
            "string" => Reference::new(STRING_RESOLVER),
            "ReflectionParameter" => Reference::new("type_info.resolver.reflection_parameter.phpdoc_aware"),
            "ReflectionProperty" => Reference::new("type_info.resolver.reflection_property.phpdoc_aware"),
            "ReflectionFunctionAbstract" => Reference::new("type_info.resolver.reflection_return.phpdoc_aware"),
        ];
        resolvers.union(&locator.values());
        resolver.replace_argument(0, ServiceLocatorArgument::new(resolvers))?;

        container
            .get_definition("type_info.type_context_factory")?
            .replace_argument(1, aliases)?;
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for TypeInfoBundle {}
