//! The service definitions of `Resources/config/security_debug.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::{InvalidBehavior, Result};

const TRACEABLE_ACCESS_DECISION_MANAGER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\TraceableAccessDecisionManager";
const TRACEABLE_FIREWALL_LISTENER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Debug\\TraceableFirewallListener";
const VOTE_LISTENER: &str = "Symfony\\Bundle\\SecurityBundle\\EventListener\\VoteListener";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("debug.security.access.decision_manager"),
            Some(TRACEABLE_ACCESS_DECISION_MANAGER),
        )?
        .decorate(
            Some("security.access.decision_manager"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![service(
            "debug.security.access.decision_manager.inner"
        )])?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore"],
        )?;
    services
        .set(
            Some("debug.security.voter.vote_listener"),
            Some(VOTE_LISTENER),
        )?
        .args(php_array![service(
            "debug.security.access.decision_manager"
        )])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("debug.security.firewall"),
            Some(TRACEABLE_FIREWALL_LISTENER),
        )?
        .args(php_array![
            service("security.firewall.map"),
            service("security.logout_url_generator")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services.alias("security.firewall", "debug.security.firewall")?;

    Ok(())
}
