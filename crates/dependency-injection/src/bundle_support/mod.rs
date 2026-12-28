//! What the components' bundles share in Rust: the bundle's embedded
//! files (`getPath()`, its class file, `Resources/config/*.php`), the
//! PHP operations of a configuration tree's closures ([`tree`]) and
//! those of an extension's `load()` ([`config`]), the objects of the
//! services ([`service`]) and `LazyString::fromCallable()`
//! ([`lazy_string`]). [`mapping_files`] finds the mapping files of the
//! serializer and the validator.
//!
//! Upstream: none

pub mod config;
pub mod lazy_string;
pub mod mapping_files;
pub mod php_functions;
pub mod service;
pub mod tree;

pub use config::Classes;
use php2rs_compatibility_tools::value::{PhpArray, Value};
pub use service::Service;

use crate::Result;
use crate::class_metadata::ClassRegistry;
use crate::loader::configurator::ContainerConfigurator;
use crate::loader::{ConfigCallable, IgnoreErrors, PhpFile};

/// The Rust port of a `Resources/config/*.php` file.
type Configure = fn(&ContainerConfigurator) -> Result<()>;

/// The files of a bundle, embedded under `vendor://` (see
/// [`symfony_finder::embedded`]), so that it loads its services as
/// upstream does: through `$configurator->import()`.
#[derive(Debug, Clone, Copy)]
pub struct BundleFiles {
    /// The bundle's directory (`__DIR__`), relative to the embedded
    /// vendor directory: `symfony/lock`.
    pub dir: &'static str,
    /// The file of the bundle's class: `LockBundle.php`.
    pub class_file: &'static str,
    /// The service files, relative to `dir`, and their Rust ports.
    pub configs: &'static [(&'static str, Configure)],
}

impl BundleFiles {
    /// Embeds the files; the bundle's `getPath()`.
    pub fn embed(&self) -> String {
        let dir = symfony_finder::embedded::embed(self.dir, b"");
        symfony_finder::embedded::embed(&format!("{}/{}", self.dir, self.class_file), b"");
        for (file, _) in self.configs {
            symfony_finder::embedded::embed(&format!("{}/{file}", self.dir), b"");
        }
        dir
    }

    /// `(new \ReflectionObject($bundle))->getFileName()`.
    pub fn file_name(&self) -> Vec<u8> {
        format!("vendor://{}/{}", self.dir, self.class_file).into_bytes()
    }

    /// The service files for
    /// [`crate::extension::ConfigurableExtensionInterface::php_files`].
    pub fn php_files(&self) -> Vec<(String, PhpFile)> {
        self.configs
            .iter()
            .map(|(file, configure)| {
                let configure = *configure;
                (
                    format!("vendor://{}/{file}", self.dir),
                    PhpFile::callable(ConfigCallable::new(move |arguments| {
                        configure(&arguments.configurator)
                    })),
                )
            })
            .collect()
    }
}

/// `$configurator->import($file)`.
pub fn import(configurator: &ContainerConfigurator, file: &str) -> Result<()> {
    configurator.import(file, None, IgnoreErrors::Bool(false), &Value::Null)
}

/// The arguments of an attribute, by position or by name:
/// `$attribute->$name` before the attribute's defaults.
pub fn attribute_argument<'a>(
    arguments: &'a PhpArray,
    position: i64,
    name: &str,
) -> Option<&'a Value> {
    arguments
        .get(&php2rs_compatibility_tools::value::Key::from(name))
        .or_else(|| arguments.get(&php2rs_compatibility_tools::value::Key::Int(position)))
}

/// Registers the run-time classes of this component that a kernel's
/// container creates, and the functions that service files call.
pub fn register_run_time_classes(registry: &mut ClassRegistry) {
    crate::service_locator::register_classes(registry);
    crate::closure::register_classes(registry);
    crate::services_resetter::register_classes(registry);
    crate::reverse_container::register_classes(registry);
    crate::kernel::file_locator::register_classes(registry);
    crate::config::run_time::register_classes(registry);
    crate::parameter_bag::container_bag_object::register_classes(registry);
    crate::env_var_classes::register_classes(registry);
    php_functions::register_functions(registry);
}
