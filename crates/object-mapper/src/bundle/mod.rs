//! Port of `ObjectMapperBundle.php`: the object mapper, its metadata factories and their cache
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper ObjectMapperBundle.php

mod object_mapper;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, attribute_argument, import};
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

use crate::dependency_injection::ReverseMappingPass;
use crate::dependency_injection::factory_services::{
    SHARED_CLASS_METADATA_FACTORY, SHARED_PROPERTY_METADATA_FACTORY,
    SHARED_PROPERTY_NAME_COLLECTION_FACTORY,
};
use crate::{condition_callable_interface, transform_callable_interface};

/// `ObjectMapperBundle::class`.
pub const OBJECT_MAPPER_BUNDLE: &str = "Symfony\\Component\\ObjectMapper\\ObjectMapperBundle";
/// `Map::class`.
const MAP: &str = "Symfony\\Component\\ObjectMapper\\Attribute\\Map";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/object-mapper",
    class_file: "ObjectMapperBundle.php",
    configs: &[(
        "Resources/config/object_mapper.php",
        object_mapper::configure,
    )],
};

/// `class ObjectMapperBundle extends AbstractBundle`: the subclass's methods;
/// [`ObjectMapperBundle::bundle`] is `new ObjectMapperBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ObjectMapperBundle;

impl ObjectMapperBundle {
    /// `new ObjectMapperBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(OBJECT_MAPPER_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for ObjectMapperBundle {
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

impl ConfigurableExtensionInterface for ObjectMapperBundle {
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
        import(configurator, "Resources/config/object_mapper.php")?;

        let mut container = lock(container);
        // attribute metadata is read from the classes at runtime, so it cannot be invalidated in debug mode
        if container.get_parameter("kernel.debug")?.is_truthy() {
            for id in [
                "object_mapper.metadata.cache_warmer",
                "object_mapper.metadata.cache_class_metadata_factory",
                "object_mapper.metadata.cache_property_name_collection_factory",
                "object_mapper.metadata.cache_property_metadata_factory",
            ] {
                container.remove_definition(id);
            }
        } else {
            // the containers created by kernel resets share the metadata they load, until the container is rebuilt
            for (factory, class) in [
                ("class_metadata_factory", SHARED_CLASS_METADATA_FACTORY),
                (
                    "property_name_collection_factory",
                    SHARED_PROPERTY_NAME_COLLECTION_FACTORY,
                ),
                (
                    "property_metadata_factory",
                    SHARED_PROPERTY_METADATA_FACTORY,
                ),
            ] {
                container
                    .register(
                        &format!("object_mapper.metadata.shared_{factory}"),
                        Some(class),
                    )?
                    .set_decorated_service(
                        Some(&format!("object_mapper.{factory}")),
                        None,
                        0,
                        InvalidBehavior::Exception,
                    )?
                    .set_arguments(php_array![
                        Reference::new(".inner"),
                        Parameter::new("container.build_id")
                    ]);
            }
        }

        container
            .register_for_autoconfiguration(transform_callable_interface::INTERFACE)
            .add_tag("object_mapper.transform_callable", PhpArray::new());
        container
            .register_for_autoconfiguration(condition_callable_interface::INTERFACE)
            .add_tag("object_mapper.condition_callable", PhpArray::new());

        container.register_attribute_for_autoconfiguration_with_reflector(
            MAP,
            Arc::new(
                |definition: &Definition, attribute: &AttributeMetadata, reflector: &Reflector| {
                    let Reflector::Class(class) = reflector else {
                        return Ok(());
                    };
                    let class_of = |position: i64, name: &str| {
                        attribute_argument(&attribute.arguments, position, name)
                            .filter(|value| !value.is_null())
                            .cloned()
                            .unwrap_or_else(|| Value::from(class.name.as_str()))
                    };
                    definition.add_resource_tag(
                        "object_mapper.map",
                        php_array![
                            "source" => class_of(1, "source"),
                            "target" => class_of(0, "target"),
                        ],
                    );
                    Ok(())
                },
            ),
            AttributeConfiguratorReflector::Typed(vec!["ReflectionClass".to_owned()]),
        );
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for ObjectMapperBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(ReverseMappingPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}
