//! `SecurityBundle`'s service files (`Resources/config/*.php`): each file
//! is embedded under [`CONFIG_DIR`] (see [`symfony_finder::embedded`]) and
//! its Rust port is what the `PhpFileLoader` that loads it runs.
//!
//! Upstream: none

mod collectors;
mod console;
mod debug_console;
mod password_hasher;
mod security;
mod security_authenticator;
mod security_authenticator_access_token;
mod security_authenticator_login_link;
mod security_authenticator_oidc_login;
mod security_authenticator_remember_me;
mod security_debug;
mod security_listeners;
mod security_role_hierarchy_dump_command;
mod templating_twig;

use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};

/// `vendor/symfony/security-bundle/Resources/config`, relative to the
/// embedded vendor directory.
pub const CONFIG_DIR: &str = "symfony/security-bundle/Resources/config";

type Configure = fn(&ContainerConfigurator) -> Result<()>;

/// The service files and their ports.
const FILES: &[(&str, Configure)] = &[
    ("collectors.php", collectors::configure),
    ("console.php", console::configure),
    ("debug_console.php", debug_console::configure),
    ("password_hasher.php", password_hasher::configure),
    ("security.php", security::configure),
    (
        "security_authenticator.php",
        security_authenticator::configure,
    ),
    (
        "security_authenticator_access_token.php",
        security_authenticator_access_token::configure,
    ),
    (
        "security_authenticator_login_link.php",
        security_authenticator_login_link::configure,
    ),
    (
        "security_authenticator_oidc_login.php",
        security_authenticator_oidc_login::configure,
    ),
    (
        "security_authenticator_remember_me.php",
        security_authenticator_remember_me::configure,
    ),
    ("security_debug.php", security_debug::configure),
    ("security_listeners.php", security_listeners::configure),
    (
        "security_role_hierarchy_dump_command.php",
        security_role_hierarchy_dump_command::configure,
    ),
    ("templating_twig.php", templating_twig::configure),
];

/// The service files, embedded, with their Rust ports: each file's URL
/// (`vendor://symfony/security-bundle/Resources/config/<name>.php`) and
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
