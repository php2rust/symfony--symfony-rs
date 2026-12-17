//! `DebugBundle`'s service file (`Resources/config/services.php`): the file
//! is embedded under [`CONFIG_DIR`] (see [`symfony_finder::embedded`]) and
//! its Rust port is what the `PhpFileLoader` that loads it runs.
//!
//! Upstream: none

mod services;

use std::sync::PoisonError;

use symfony_dependency_injection::class_metadata::ClassKind;
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile, SharedContainer};

/// `vendor/symfony/debug-bundle/Resources/config`, relative to the
/// embedded vendor directory.
pub const CONFIG_DIR: &str = "symfony/debug-bundle/Resources/config";

/// `class_exists($class)` (`interface_exists()` with `interface`) through
/// the container's class registry.
fn exists(container: &SharedContainer, class: &str, interface: bool) -> bool {
    let registry = container
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .class_registry();
    registry.class(class).is_some_and(|c| {
        if interface {
            matches!(c.kind, ClassKind::Interface)
        } else {
            matches!(c.kind, ClassKind::Class | ClassKind::Enum)
        }
    })
}

/// The service file, embedded, with its Rust port: the file's URL
/// (`vendor://symfony/debug-bundle/Resources/config/services.php`) and
/// the port, for `PhpFileLoader::register()`.
pub fn php_files() -> Vec<(String, PhpFile)> {
    vec![(
        symfony_finder::embedded::embed(&format!("{CONFIG_DIR}/services.php"), b""),
        PhpFile::callable(ConfigCallable::new(|arguments| {
            let console_formatter = exists(
                &arguments.container,
                crate::services::CONSOLE_FORMATTER,
                false,
            ) && exists(
                &arguments.container,
                crate::services::FORMATTER_INTERFACE,
                true,
            );
            services::configure(&arguments.configurator, console_formatter)
        })),
    )]
}
