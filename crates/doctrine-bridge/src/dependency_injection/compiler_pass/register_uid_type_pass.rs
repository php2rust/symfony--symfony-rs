//! Port of Symfony\Bridge\Doctrine\DependencyInjection\CompilerPass\RegisterUidTypePass:
//! registers the `uuid` and `ulid` DBAL types when symfony/uid is
//! installed.
//!
//! `class_exists()` looks the class up in the container's class
//! registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge DependencyInjection/CompilerPass/RegisterUidTypePass.php

use php2rs_compatibility_tools::value::{Key, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `Symfony\Component\Uid\AbstractUid::class`.
const ABSTRACT_UID: &str = "Symfony\\Component\\Uid\\AbstractUid";

/// `final class RegisterUidTypePass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegisterUidTypePass;

impl RegisterUidTypePass {
    /// `RegisterUidTypePass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\DependencyInjection\\CompilerPass\\RegisterUidTypePass";

    /// `new RegisterUidTypePass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RegisterUidTypePass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if container.class_registry().class(ABSTRACT_UID).is_none() {
            return Ok(());
        }

        if !container.has_parameter("doctrine.dbal.connection_factory.types") {
            return Ok(());
        }

        let mut type_definition = container
            .get_parameter("doctrine.dbal.connection_factory.types")?
            .as_array()
            .cloned()
            .unwrap_or_default();

        for (name, class) in [
            ("uuid", "Symfony\\Bridge\\Doctrine\\Types\\UuidType"),
            ("ulid", "Symfony\\Bridge\\Doctrine\\Types\\UlidType"),
        ] {
            if type_definition
                .get(&Key::from(name))
                .is_none_or(Value::is_null)
            {
                type_definition.insert(name, Value::from(php_array!["class" => class]));
            }
        }

        container.set_parameter(
            "doctrine.dbal.connection_factory.types",
            Value::Array(type_definition),
        )?;
        Ok(())
    }
}
