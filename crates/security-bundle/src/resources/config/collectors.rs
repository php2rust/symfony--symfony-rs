//! The service definitions of `Resources/config/collectors.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/collectors.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, inline_service, service,
};

const MERMAID_DUMPER: &str = "Symfony\\Component\\Security\\Core\\Dumper\\MermaidDumper";
const SECURITY_DATA_COLLECTOR: &str =
    "Symfony\\Bundle\\SecurityBundle\\DataCollector\\SecurityDataCollector";
const SECURITY_DATA_COLLECTOR_LISTENER: &str =
    "Symfony\\Bundle\\SecurityBundle\\DataCollector\\EventListener\\SecurityDataCollectorListener";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(Some("data_collector.security"), Some(SECURITY_DATA_COLLECTOR))?.args(php_array![service("security.untracked_token_storage"), service("security.role_hierarchy"), service("security.logout_url_generator"), service("security.access.decision_manager"), service("security.firewall.map"), service("debug.security.firewall").null_on_invalid(), service("security.impersonate_url_generator").null_on_invalid(), inline_service(Some(MERMAID_DUMPER)), service("router").null_on_invalid(), php_array!["data-controller" => "csrf-protection"]])?.tag("data_collector", php_array!["template" => "@Security/Collector/security.html.twig", "id" => "security", "priority" => 270])?;
    services
        .set(
            Some("data_collector.security.listener"),
            Some(SECURITY_DATA_COLLECTOR_LISTENER),
        )?
        .args(php_array![service("data_collector.security")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    Ok(())
}
