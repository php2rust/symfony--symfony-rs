//! Port of Symfony\Bridge\Doctrine\DependencyInjection\CompilerPass\RegisterDatePointTypePass:
//! registers the `date_point`, `day_point` and `time_point` DBAL types
//! when symfony/clock is installed.
//!
//! `class_exists()` looks the class up in the container's class
//! registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge DependencyInjection/CompilerPass/RegisterDatePointTypePass.php

use php_value::{Key, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `Symfony\Component\Clock\DatePoint::class`.
const DATE_POINT: &str = "Symfony\\Component\\Clock\\DatePoint";

/// `final class RegisterDatePointTypePass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegisterDatePointTypePass;

impl RegisterDatePointTypePass {
    /// `RegisterDatePointTypePass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\DependencyInjection\\CompilerPass\\RegisterDatePointTypePass";

    /// `new RegisterDatePointTypePass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RegisterDatePointTypePass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if container.class_registry().class(DATE_POINT).is_none() {
            return Ok(());
        }

        if !container.has_parameter("doctrine.dbal.connection_factory.types") {
            return Ok(());
        }

        let mut types = container
            .get_parameter("doctrine.dbal.connection_factory.types")?
            .as_array()
            .cloned()
            .unwrap_or_default();
        for (name, class) in [
            (
                "date_point",
                "Symfony\\Bridge\\Doctrine\\Types\\DatePointType",
            ),
            (
                "day_point",
                "Symfony\\Bridge\\Doctrine\\Types\\DayPointType",
            ),
            (
                "time_point",
                "Symfony\\Bridge\\Doctrine\\Types\\TimePointType",
            ),
        ] {
            // `??=`
            if types.get(&Key::from(name)).is_none_or(Value::is_null) {
                types.insert(name, Value::from(php_array!["class" => class]));
            }
        }
        container.set_parameter(
            "doctrine.dbal.connection_factory.types",
            Value::Array(types),
        )?;
        Ok(())
    }
}
