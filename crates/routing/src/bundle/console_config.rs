//! The service definitions of `Resources/config/console.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Resources/config/console.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_iterator,
};

const ROUTER_MATCH_COMMAND: &str = "Symfony\\Component\\Routing\\Command\\RouterMatchCommand";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("console.command.router_match"),
            Some(ROUTER_MATCH_COMMAND),
        )?
        .args(php_array![
            service("router"),
            tagged_iterator(
                "routing.expression_language_provider",
                None,
                PhpArray::new(),
                true
            )
        ])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
