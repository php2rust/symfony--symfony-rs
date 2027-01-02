//! Port of `LockBundle.php`: the lock stores and factories
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/lock LockBundle.php

mod lock_config;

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

use crate::dependency_injection::{LOCK_FACTORY, PERSISTING_STORE_INTERFACE, STORE_FACTORY};
use crate::store::SemaphoreStore;

/// `LockBundle::class`.
pub const LOCK_BUNDLE: &str = "Symfony\\Component\\Lock\\LockBundle";
const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/lock",
    class_file: "LockBundle.php",
    configs: &[("Resources/config/lock.php", lock_config::configure)],
};

/// `class LockBundle extends AbstractBundle`: the subclass's methods;
/// [`LockBundle::bundle`] is `new LockBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LockBundle;

impl LockBundle {
    /// `new LockBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(LOCK_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for LockBundle {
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
    .info("Defaults to a \"default\" resource using the semaphore store when it is supported, the flock store otherwise.")
    .accept_and_wrap(&[ExprType::String], Some(b"default"))?
    // the closure below accepts a list of stores for the "default" resource
    .attribute(b"wraps_scalars_into_list", php_array!["string"])
    .before_normalization()
    .if_array()
    .then(normalize_resources)
    .end()?
    .array_prototype()?
    .info("Each store is a DSN, a store keyword, the id of a service holding a connection, or an array with a \"service_id\" key and an \"advisory\" key.")
    .perform_no_deep_merging()
    .accept_and_wrap(&[ExprType::String], None)?
    // acceptAndWrap() doesn't list null as an accepted value on purpose,
    // yet the XML loader can yield some and we should convert them to 'null'
    .before_normalization()
    .if_null()
    .then(|_| Ok(tree::strings(&["null"])))
    .end()?
    .before_normalization()
    .if_true_with(|v| {
        matches!(v, Value::Array(_)) && (tree::isset(v, "service_id") || tree::isset(v, "advisory"))
    })
    .then(|v| Ok(Value::Array(PhpArray::list([v]))))
    .end()?
    .variable_prototype()?
    .before_normalization()
    .if_array()
    .then(|v| {
        let mut store = tree::assoc([
            (
                "service_id",
                tree::get(&v, "service_id").cloned().unwrap_or_default(),
            ),
            (
                "advisory",
                tree::get(&v, "advisory")
                    .filter(|advisory| !advisory.is_null())
                    .cloned()
                    .unwrap_or(Value::Bool(false)),
            ),
        ]);
        if let Value::Array(v) = &v {
            store.union(v);
        }
        Ok(Value::Array(store))
    })
    .end()?
    .validate()
    .if_true_with(|v| {
        v.as_array().is_some_and(|store| {
            store.len() != 2
                || !matches!(tree::get(v, "service_id"), Some(Value::String(_)))
                || !matches!(tree::get(v, "advisory"), Some(Value::Bool(_)))
        })
    })
    .then_invalid("A lock store must be a string or an array with a \"service_id\" string and an optional \"advisory\" boolean, got %s.")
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

impl ConfigurableExtensionInterface for LockBundle {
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

        let mut resources = config::array(config, "resources");
        if resources.is_empty() {
            let store = if SemaphoreStore::is_supported() {
                "semaphore"
            } else {
                "flock"
            };
            resources = php_array!["default" => php_array![store]];
        }

        import(configurator, "Resources/config/lock.php")?;

        let mut container = lock(container);
        if !Classes(container.class_registry()).interface_exists(DENORMALIZER_INTERFACE) {
            container.remove_definition("serializer.normalizer.lock_key");
        }

        for (name, stores) in &resources {
            if let Some(stores) = stores.as_array().filter(|stores| !stores.is_empty()) {
                register_factory(&mut container, name, stores)?;
            }
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for LockBundle {}

/// A list of resources: `name => value` for `{name, value}`, `default`
/// otherwise, merged by `array_merge_recursive()`. A map with a
/// `service_id` is the store of the `default` resource.
fn normalize_resources(v: Value) -> std::result::Result<Value, ConfigError> {
    let Value::Array(list) = &v else {
        return Ok(v);
    };
    if !list.is_list() {
        return Ok(if tree::isset(&v, "service_id") {
            Value::Array(tree::assoc([("default", v)]))
        } else {
            v
        });
    }
    let mut merged = PhpArray::new();
    for resource in list.values() {
        let (name, store) = if tree::isset(resource, "name") {
            let get = |key| tree::get(resource, key).cloned().unwrap_or_default();
            (tree::offset(&get("name"))?, get("value"))
        } else {
            (Key::from("default"), resource.clone())
        };
        let store = match store {
            Value::Array(store) if !store.is_list() => {
                Value::Array(PhpArray::list([Value::Array(store)]))
            }
            store => store,
        };
        tree::merge_recursive(&mut merged, &PhpArray::from_iter([(name, store)]))?;
    }
    Ok(Value::Array(merged))
}

/// The reference to the store of `resource_store` for the resource
/// `name`, and the service id.
fn register_store(
    container: &mut ContainerBuilder,
    name: &str,
    resource_store: &Value,
) -> Result<String> {
    let text = match resource_store {
        Value::String(text) => text.to_string_lossy().into_owned(),
        _ => String::new(),
    };
    if matches!(text.as_str(), "flock" | "flock+remove" | "semaphore") {
        let id = format!(".lock.{text}.store");
        container
            .get_definition(&id)?
            .add_tag("lock.store", PhpArray::new());
        return Ok(id);
    }

    let mut used_envs = Vec::new();
    let store_dsn = container.resolve_env_placeholders(
        resource_store.clone(),
        &EnvFormat::Placeholder,
        Some(&mut used_envs),
    )?;
    let arguments = if let Value::Array(store) = resource_store {
        let reference = Reference::new(config::string(config::get(store, "service_id")));
        if config::truthy(store, "advisory") {
            php_array![reference, true]
        } else {
            php_array![reference]
        }
    } else if used_envs.is_empty()
        && !text.contains(':')
        && !matches!(text.as_str(), "in-memory" | "null")
    {
        php_array![Reference::new(text.as_str())]
    } else {
        php_array![resource_store.clone()]
    };

    let definition = Definition::new(Some(PERSISTING_STORE_INTERFACE), PhpArray::new());
    definition
        .set_factory(php_array![STORE_FACTORY, "createStore"])
        .set_arguments(arguments)
        .add_tag("lock.store", PhpArray::new())
        .add_tag(
            "kernel.reset",
            php_array!["method" => "close", "on_invalid" => "ignore", "on_shutdown" => "only"],
        );

    let id = format!(".lock.{name}.store.{}", ContainerBuilder::hash(&store_dsn));
    container.set_definition(&id, definition)?;
    Ok(id)
}

/// The stores, the factory and the alias of a resource.
fn register_factory(
    container: &mut ContainerBuilder,
    resource_name: &Key,
    resource_stores: &PhpArray,
) -> Result<()> {
    let name = config::string(&resource_name.to_value());

    // Generate stores
    let mut store_ids = Vec::new();
    for resource_store in resource_stores.values() {
        store_ids.push(register_store(container, &name, resource_store)?);
    }
    let mut store_id = store_ids.last().cloned().unwrap_or_default();

    // Wrap array of stores with CombinedStore
    if store_ids.len() > 1 {
        let stores = store_ids
            .iter()
            .map(|id| Value::from(Reference::new(id.as_str())));
        let combined_definition = Definition::child("lock.store.combined.abstract");
        combined_definition.replace_argument(0, PhpArray::list(stores))?;
        store_id = format!(
            ".lock.{name}.store.{}",
            ContainerBuilder::hash(&Value::Array(resource_stores.clone()))
        );
        container.set_definition(&store_id, combined_definition)?;
    }

    // Generate factories for each resource
    let factory_id = format!("lock.{name}.factory");
    let factory_definition = Definition::child("lock.factory.abstract");
    factory_definition
        .replace_argument(0, Reference::new(store_id))?
        .add_tag(
            "lock.factory",
            php_array!["name" => resource_name.to_value()],
        );
    container.set_definition(&factory_id, factory_definition)?;

    // provide alias for default resource
    if name == "default" {
        container.set_alias("lock.factory", Alias::new(factory_id, false))?;
        container.set_alias(LOCK_FACTORY, Alias::new("lock.factory", false))?;
    } else {
        container.register_alias_for_argument(
            &factory_id,
            LOCK_FACTORY,
            Some(&format!("{name}.lock.factory")),
            Some(&name),
        )?;
    }
    Ok(())
}
