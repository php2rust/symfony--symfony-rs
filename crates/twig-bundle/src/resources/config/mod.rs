//! `TwigBundle`'s service files (`Resources/config/*.php`): each file is
//! embedded under [`CONFIG_DIR`] (see [`symfony_finder::embedded`]) and its
//! Rust port is what the `PhpFileLoader` that loads it runs.
//!
//! Upstream: none

mod console;
mod form;
mod importmap;
mod mailer;
mod twig;
mod validator;

use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};

/// `vendor/symfony/twig-bundle/Resources/config`, relative to the embedded
/// vendor directory.
pub const CONFIG_DIR: &str = "symfony/twig-bundle/Resources/config";

type Configure = fn(&ContainerConfigurator) -> Result<()>;

/// The service files and their ports.
const FILES: &[(&str, Configure)] = &[
    ("console.php", console::configure),
    ("form.php", form::configure),
    ("importmap.php", importmap::configure),
    ("mailer.php", mailer::configure),
    ("twig.php", twig::configure),
    ("validator.php", validator::configure),
];

/// The service files, embedded, with their Rust ports: each file's URL
/// (`vendor://symfony/twig-bundle/Resources/config/<name>.php`) and the
/// port, for `PhpFileLoader::register()`.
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
