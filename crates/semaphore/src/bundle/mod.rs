//! Port of `SemaphoreBundle.php`: the semaphore stores and factories
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/semaphore SemaphoreBundle.php

mod semaphore_config;
pub mod services;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, config, import, tree};
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{Alias, ContainerBuilder, Definition, Reference, Result};

use self::services::{PERSISTING_STORE_INTERFACE, SEMAPHORE_FACTORY, STORE_FACTORY};

/// `SemaphoreBundle::class`.
pub const SEMAPHORE_BUNDLE: &str = "Symfony\\Component\\Semaphore\\SemaphoreBundle";
const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/semaphore",
    class_file: "SemaphoreBundle.php",
    configs: &[(
        "Resources/config/semaphore.php",
        semaphore_config::configure,
    )],
};

/// `class SemaphoreBundle extends AbstractBundle`: the subclass's methods;
/// [`SemaphoreBundle::bundle`] is `new SemaphoreBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SemaphoreBundle;

impl SemaphoreBundle {
    /// `new SemaphoreBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(SEMAPHORE_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for SemaphoreBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
            .root_node()
            .normalize_keys(false)
            .accept_and_wrap(&[ExprType::String, ExprType::Array], Some(b"resources"))?
            .can_be_disabled(None)?
            .children()
            .array_node("resources", Some("resource"))?
            .normalize_keys(false)
            .use_attribute_as_key("name", true)
            .accept_and_wrap(&[ExprType::String], Some(b"default"))?
            .before_normalization()
            .if_array()
            .then(normalize_resources)
            .end()?
            .prototype("scalar")?
            .end()
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for SemaphoreBundle {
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

        import(configurator, "Resources/config/semaphore.php")?;

        let mut container = lock(container);
        if !Classes(container.class_registry()).interface_exists(DENORMALIZER_INTERFACE) {
            container.remove_definition("serializer.normalizer.semaphore_key");
        }

        // $usedEnvs is not reset between the resources: once a DSN used an env
        // var, the later ones are kept as they are.
        let mut used_envs = Vec::new();
        for (resource_name, resource_store) in &config::array(config, "resources") {
            let name = config::string(&resource_name.to_value());
            let store_dsn = container.resolve_env_placeholders(
                resource_store.clone(),
                &EnvFormat::Placeholder,
                Some(&mut used_envs),
            )?;

            let dsn = config::string(&store_dsn);
            let connection = if !used_envs.is_empty() {
                resource_store.clone()
            } else if let Some(lock) = dsn.strip_prefix("lock://") {
                // substr($storeDsn, 7) ?: 'default'
                let lock = if matches!(lock, "" | "0") {
                    "default"
                } else {
                    lock
                };
                Value::from(Reference::new(format!("lock.{lock}.factory")))
            } else if !dsn.contains("://") {
                Value::from(Reference::new(dsn.as_str()))
            } else {
                resource_store.clone()
            };

            let store_definition =
                Definition::new(Some(PERSISTING_STORE_INTERFACE), PhpArray::new());
            store_definition
        .set_factory(php_array![STORE_FACTORY, "createStore"])
        .set_arguments(php_array![connection])
        .add_tag(
            "kernel.reset",
            php_array!["method" => "close", "on_invalid" => "ignore", "on_shutdown" => "only"],
        );

            let store_definition_id = format!(
                ".semaphore.{name}.store.{}",
                ContainerBuilder::hash(&store_dsn)
            );
            container.set_definition(&store_definition_id, store_definition)?;

            // Generate factories for each resource
            let factory_id = format!("semaphore.{name}.factory");
            let factory_definition = Definition::child("semaphore.factory.abstract");
            factory_definition.replace_argument(0, Reference::new(store_definition_id))?;
            container.set_definition(&factory_id, factory_definition)?;

            // provide alias for default resource
            if name == "default" {
                container.set_alias("semaphore.factory", Alias::new(factory_id, false))?;
                container.set_alias(SEMAPHORE_FACTORY, Alias::new("semaphore.factory", false))?;
            } else {
                container.register_alias_for_argument(
                    &factory_id,
                    SEMAPHORE_FACTORY,
                    Some(&format!("{name}.semaphore.factory")),
                    Some(&name),
                )?;
            }
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for SemaphoreBundle {}

/// A list of resources: `name => value` for `{name, value}`, `default`
/// otherwise, merged by `array_merge_recursive()`.
fn normalize_resources(v: Value) -> std::result::Result<Value, ConfigError> {
    let Value::Array(list) = &v else {
        return Ok(v);
    };
    if !list.is_list() {
        return Ok(v);
    }
    let mut merged = PhpArray::new();
    for resource in list.values() {
        let (name, store) = if tree::isset(resource, "name") {
            let get = |key| tree::get(resource, key).cloned().unwrap_or_default();
            (tree::offset(&get("name"))?, get("value"))
        } else {
            (Key::from("default"), resource.clone())
        };
        tree::merge_recursive(&mut merged, &PhpArray::from_iter([(name, store)]))?;
    }
    Ok(Value::Array(merged))
}
