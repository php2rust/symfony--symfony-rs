//! The service definitions of `Resources/config/debug_console.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/debug_console.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, param, service, tagged_locator,
};

const DEBUG_FIREWALL_COMMAND: &str =
    "Symfony\\Bundle\\SecurityBundle\\Command\\DebugFirewallCommand";
const DEBUG_ROLES_COMMAND: &str = "Symfony\\Bundle\\SecurityBundle\\Command\\DebugRolesCommand";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.command.debug_firewall"),
            Some(DEBUG_FIREWALL_COMMAND),
        )?
        .args(php_array![
            param("security.firewalls"),
            service("security.firewall.context_locator"),
            tagged_locator(
                "event_dispatcher.dispatcher",
                Some("name"),
                PhpArray::new(),
                true
            ),
            PhpArray::new(),
            false
        ])?
        .tag("console.command", php_array!["command" => "debug:firewall"])?;
    services
        .set(
            Some("security.command.debug_role_hierarchy"),
            Some(DEBUG_ROLES_COMMAND),
        )?
        .args(php_array![service("debug.security.role_hierarchy")])?
        .tag("console.command", php_array!["command" => "debug:roles"])?;

    Ok(())
}
