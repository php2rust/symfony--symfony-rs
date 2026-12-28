//! Port of RegisterDebugRoleHierarchyPass.php: the role
//! hierarchy that the `debug:roles` command reads.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/RegisterDebugRoleHierarchyPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use super::pass;

/// `RoleHierarchy::class`.
const ROLE_HIERARCHY: &str = "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchy";
/// `DebugRoleHierarchy::class`.
const DEBUG_ROLE_HIERARCHY: &str = "Symfony\\Bundle\\SecurityBundle\\Debug\\DebugRoleHierarchy";

pass!(
    /// `class RegisterDebugRoleHierarchyPass implements CompilerPassInterface`.
    RegisterDebugRoleHierarchyPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\RegisterDebugRoleHierarchyPass"
);

impl CompilerPassInterface for RegisterDebugRoleHierarchyPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("security.role_hierarchy") {
            container.remove_definition("security.command.debug_role_hierarchy");
            return Ok(());
        }

        let mut definition = container.find_definition("security.role_hierarchy")?;
        if definition.class().as_deref() == Some(ROLE_HIERARCHY) {
            let hierarchy: Value = definition.argument(0)?;
            definition = Definition::new(Some(DEBUG_ROLE_HIERARCHY), PhpArray::list([hierarchy]));
        }
        container.set_definition("debug.security.role_hierarchy", definition)?;
        Ok(())
    }
}
