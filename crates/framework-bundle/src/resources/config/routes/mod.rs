//! `FrameworkBundle`'s routing files (`Resources/config/routing/*.php`):
//! each file is embedded under [`ROUTING_DIR`] (see
//! [`symfony_finder::embedded`]) and its Rust port is registered for every
//! routing `PhpFileLoader` ([`symfony_routing::loader::register_port`]),
//! so an application's `import()` of the file runs it. The module is
//! `routes`, as `routing` is the port of the service file `routing.php`.
//!
//! Upstream: none

mod errors;
mod webhook;

use std::sync::Once;

use symfony_config::Error as ConfigError;
use symfony_routing::loader::configurator::RoutingConfigurator;
use symfony_routing::loader::{PhpFile, register_port};

/// `vendor/symfony/framework-bundle/Resources/config/routing`, relative
/// to the embedded vendor directory.
pub const ROUTING_DIR: &str = "symfony/framework-bundle/Resources/config/routing";

type Configure = fn(&RoutingConfigurator) -> Result<(), ConfigError>;

/// The routing files and their ports.
const FILES: &[(&str, Configure)] = &[
    ("errors.php", errors::configure),
    ("webhook.php", webhook::configure),
];

/// Embeds the routing files and registers their ports (once): the files
/// are at `vendor://symfony/framework-bundle/Resources/config/routing/<name>.php`.
pub fn install() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        for &(name, configure) in FILES {
            let url = symfony_finder::embedded::embed(&format!("{ROUTING_DIR}/{name}"), b"");
            register_port(&url, PhpFile::callable(configure));
        }
    });
}
