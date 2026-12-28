//! Port of Symfony\Bundle\SecurityBundle\Resources\config\security_role_hierarchy_dump_command.php: the
//! service definitions `SecurityExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/security_role_hierarchy_dump_command.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.command.role_hierarchy_dump"),
            Some("Symfony\\Bundle\\SecurityBundle\\Command\\SecurityRoleHierarchyDumpCommand"),
        )?
        .args(php_array![service("security.role_hierarchy")])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
