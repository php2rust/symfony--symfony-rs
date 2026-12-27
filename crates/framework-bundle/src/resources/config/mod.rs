//! `FrameworkBundle`'s service files (`Resources/config/*.php`): each file
//! is embedded under [`CONFIG_DIR`] (see [`symfony_finder::embedded`]) and
//! its Rust port is what the `PhpFileLoader` that loads it runs.
//!
//! What a file asks PHP (`class_exists()`) is asked of the container's
//! class registry.
//!
//! Upstream: none

mod cache_debug;
mod collectors;
mod console;
mod debug;
mod debug_prod;
mod error_renderer;
mod esi;
mod form;
mod form_csrf;
mod form_debug;
mod fragment_listener;
mod fragment_renderer;
mod profiling;
mod request;
pub mod routes;
mod secrets;
mod security_csrf;
mod services;
mod session;
mod ssi;
mod test;
mod web;

use std::sync::PoisonError;

use symfony_dependency_injection::Result;
use symfony_dependency_injection::class_metadata::ClassKind;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile, SharedContainer};

/// `vendor/symfony/framework-bundle/Resources/config`, relative to the
/// embedded vendor directory.
pub const CONFIG_DIR: &str = "symfony/framework-bundle/Resources/config";

type Configure = fn(&ContainerConfigurator) -> Result<()>;

/// The files whose port needs only the configurator.
const FILES: &[(&str, Configure)] = &[
    ("cache_debug.php", cache_debug::configure),
    ("collectors.php", collectors::configure),
    ("console.php", console::configure),
    ("debug.php", debug::configure),
    ("debug_prod.php", debug_prod::configure),
    ("error_renderer.php", error_renderer::configure),
    ("esi.php", esi::configure),
    ("form.php", form::configure),
    ("form_csrf.php", form_csrf::configure),
    ("form_debug.php", form_debug::configure),
    ("fragment_listener.php", fragment_listener::configure),
    ("fragment_renderer.php", fragment_renderer::configure),
    ("profiling.php", profiling::configure),
    ("request.php", request::configure),
    ("secrets.php", secrets::configure),
    ("security_csrf.php", security_csrf::configure),
    ("services.php", services::configure),
    ("session.php", session::configure),
    ("ssi.php", ssi::configure),
    ("test.php", test::configure),
    ("web.php", web::configure),
];

/// `class_exists($class)` through the container's class registry.
fn class_exists(container: &SharedContainer, class: &str) -> bool {
    let registry = container
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .class_registry();
    registry
        .class(class)
        .is_some_and(|c| matches!(c.kind, ClassKind::Class | ClassKind::Enum))
}

/// Embeds the service files (an empty file each), so that `is_file()`
/// sees them before the extension loads them, as PHP sees the files of
/// the installed package: `StimulusExtension::prepend()` and the other
/// UX extensions' look for `Resources/config/asset_mapper.php` while
/// the extensions prepend their configuration. `FrameworkBundle::new()`
/// calls it.
pub fn embed_files() {
    for (name, _) in FILES {
        symfony_finder::embedded::embed(&format!("{CONFIG_DIR}/{name}"), b"");
    }
    routes::install();
}

/// The service files, embedded, with their Rust ports: each file's URL
/// (`vendor://symfony/framework-bundle/Resources/config/<name>.php`) and
/// the port, for `PhpFileLoader::register()`.
pub fn php_files() -> Vec<(String, PhpFile)> {
    FILES
        .iter()
        .map(|&(name, configure)| {
            (
                symfony_finder::embedded::embed(&format!("{CONFIG_DIR}/{name}"), b""),
                PhpFile::callable(ConfigCallable::new(move |arguments| {
                    configure(&arguments.configurator)
                })),
            )
        })
        .collect()
}
