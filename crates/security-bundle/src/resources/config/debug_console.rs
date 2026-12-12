//! Port of Symfony\Bundle\SecurityBundle\Resources\config\debug_console.php: the
//! service definitions `SecurityExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/debug_console.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, param, service, tagged_locator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.command.debug_firewall"),
            Some("Symfony\\Bundle\\SecurityBundle\\Command\\DebugFirewallCommand"),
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
            Value::Bool(false)
        ])?
        .tag("console.command", php_array!["command" => "debug:firewall"])?;

    Ok(())
}
