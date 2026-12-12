//! Port of Symfony\Bundle\SecurityBundle\Resources\config\collectors.php: the
//! service definitions `SecurityExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/collectors.php

use php_value::{Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("data_collector.security"), Some("Symfony\\Bundle\\SecurityBundle\\DataCollector\\SecurityDataCollector"))?
        .args(php_array![service("security.untracked_token_storage"), service("security.role_hierarchy"), service("security.logout_url_generator"), service("security.access.decision_manager"), service("security.firewall.map"), service("debug.security.firewall").null_on_invalid()])?
        .tag("data_collector", php_array!["template" => "@Security/Collector/security.html.twig", "id" => "security", "priority" => Value::Int(270)])?;

    Ok(())
}
