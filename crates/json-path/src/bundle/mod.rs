//! Port of `JsonPathBundle.php`: the crawler with the application's functions
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-path JsonPathBundle.php

mod json_path_config;
pub mod json_path_pass;
pub mod services;

use std::sync::Arc;

pub use json_path_pass::JsonPathPass;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, attribute_argument, import};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, Reflector, current_class_registry,
};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Result};

use crate::FunctionReturnType;

/// `JsonPathBundle::class`.
pub const JSON_PATH_BUNDLE: &str = "Symfony\\Component\\JsonPath\\JsonPathBundle";
/// `AsJsonPathFunction::class`.
pub const AS_JSON_PATH_FUNCTION: &str =
    "Symfony\\Component\\JsonPath\\Attribute\\AsJsonPathFunction";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/json-path",
    class_file: "JsonPathBundle.php",
    configs: &[(
        "Resources/config/json_path.php",
        json_path_config::configure,
    )],
};

/// `class JsonPathBundle extends AbstractBundle`: the subclass's methods;
/// [`JsonPathBundle::bundle`] is `new JsonPathBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonPathBundle;

impl JsonPathBundle {
    /// `new JsonPathBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(JSON_PATH_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for JsonPathBundle {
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

impl ConfigurableExtensionInterface for JsonPathBundle {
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
        import(configurator, "Resources/config/json_path.php")?;

        lock(container).register_attribute_for_autoconfiguration(
    AS_JSON_PATH_FUNCTION,
    Arc::new(|definition: &Definition, attribute: &AttributeMetadata, reflector: &Reflector| {
        let Reflector::Class(class) = reflector else {
            return Ok(());
        };
        let invoke = current_class_registry().and_then(|registry| registry.find_method(class, "__invoke"));
        let Some((_, invoke)) = invoke else {
            return Err(Error::logic(
                format!("The \"{AS_JSON_PATH_FUNCTION}\" attribute can only be applied to invokable classes, \"{}\" is not invokable.", class.name),
            ));
        };

        let return_type = match attribute_argument(&attribute.arguments, 1, "returnType") {
            Some(Value::Object(case)) => case.downcast_ref::<EnumCase>().and_then(|case| case.value().cloned()).unwrap_or_default(),
            _ => Value::from(FunctionReturnType::Value.value()),
        };
        let required = invoke.parameters.iter().filter(|p| !p.is_optional && !p.is_variadic).count();
        definition.add_tag("json_path.function", php_array![
            "name" => attribute_argument(&attribute.arguments, 0, "name").cloned().unwrap_or_default(),
            "return_type" => return_type,
            "arity" => i64::try_from(required).unwrap_or(i64::MAX),
        ]);
        Ok(())
    }),
);
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for JsonPathBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(Pass::new(JsonPathPass), PassType::BeforeOptimization, 0)?;
        Ok(())
    }
}
