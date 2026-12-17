//! `WebProfilerBundle`'s routing files (`Resources/config/routing/*.php`):
//! each file is embedded under [`ROUTING_DIR`] (see
//! [`symfony_finder::embedded`]) and its Rust port is registered for every
//! routing `PhpFileLoader` ([`symfony_routing::loader::register_port`]),
//! so an application's `import()` of the file runs it.
//!
//! Upstream: none

mod profiler;
mod wdt;

use std::sync::Once;

use symfony_config::Error as ConfigError;
use symfony_routing::loader::configurator::RoutingConfigurator;
use symfony_routing::loader::{PhpFile, register_port};

/// `vendor/symfony/web-profiler-bundle/Resources/config/routing`, relative
/// to the embedded vendor directory.
pub const ROUTING_DIR: &str = "symfony/web-profiler-bundle/Resources/config/routing";

type Configure = fn(&RoutingConfigurator) -> Result<(), ConfigError>;

/// The routing files and their ports.
const FILES: &[(&str, Configure)] = &[
    ("profiler.php", profiler::configure),
    ("wdt.php", wdt::configure),
];

/// Embeds the routing files and registers their ports (once). Returns
/// nothing: the files are at
/// `vendor://symfony/web-profiler-bundle/Resources/config/routing/<name>.php`.
pub fn install() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        for &(name, configure) in FILES {
            let url = symfony_finder::embedded::embed(&format!("{ROUTING_DIR}/{name}"), b"");
            register_port(&url, PhpFile::callable(configure));
        }
    });
}
