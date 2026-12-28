//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\RegisterLdapLocatorPass.php:
//! the `security.ldap_locator` service locator of the `ldap` services.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/RegisterLdapLocatorPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use super::pass;
use crate::dependency_injection::security_extension::ref_value;

/// `ServiceLocator::class`.
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";

pass!(
    /// `class RegisterLdapLocatorPass implements CompilerPassInterface`.
    RegisterLdapLocatorPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\RegisterLdapLocatorPass"
);

impl CompilerPassInterface for RegisterLdapLocatorPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let definition = container.set_definition(
            "security.ldap_locator",
            Definition::new(Some(SERVICE_LOCATOR), PhpArray::new()),
        )?;

        let mut locators = PhpArray::new();
        let ids = container.find_tagged_service_ids("ldap", false)?;
        for id in ids.keys() {
            locators.insert(
                Key::from(PhpString::from(id)),
                ServiceClosureArgument::new(ref_value(id)).to_value(),
            );
            container.get_definition(id)?.add_tag(
                "kernel.reset",
                php2rs_compatibility_tools::value::php_array!["method" => "reset", "on_invalid" => "ignore"],
            );
        }

        definition.add_argument(Value::Array(locators));
        Ok(())
    }
}
