//! Port of Symfony\Bridge\Doctrine\DependencyInjection\CompilerPass\RegisterDatePointTypePass:
//! registers the `date_point`, `day_point` and `time_point` DBAL types
//! when symfony/clock is installed, and maps `DatePoint` properties to
//! the `date_point` type in every entity manager's configuration when the
//! ORM is installed.
//!
//! `class_exists()` looks the class up in the container's class
//! registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge DependencyInjection/CompilerPass/RegisterDatePointTypePass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

/// `Symfony\Component\Clock\DatePoint::class`.
const DATE_POINT: &str = "Symfony\\Component\\Clock\\DatePoint";

/// `Doctrine\ORM\Mapping\DefaultTypedFieldMapper::class`.
const DEFAULT_TYPED_FIELD_MAPPER: &str = "Doctrine\\ORM\\Mapping\\DefaultTypedFieldMapper";

/// `Doctrine\ORM\Mapping\ChainTypedFieldMapper::class`.
const CHAIN_TYPED_FIELD_MAPPER: &str = "Doctrine\\ORM\\Mapping\\ChainTypedFieldMapper";

/// `preg_match('/^doctrine\.orm\.\w+_configuration$/D', $id)`.
fn is_orm_configuration(id: &str) -> bool {
    id.strip_prefix("doctrine.orm.")
        .and_then(|id| id.strip_suffix("_configuration"))
        .is_some_and(|name| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
}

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

        if container
            .class_registry()
            .class(DEFAULT_TYPED_FIELD_MAPPER)
            .is_none()
        {
            return Ok(());
        }

        let mapper_definition = Definition::new(
            Some(DEFAULT_TYPED_FIELD_MAPPER),
            php_array![php_array![DATE_POINT => "date_point"]],
        );

        for (id, configuration) in container.get_definitions().iter() {
            if !is_orm_configuration(id) {
                continue;
            }

            let mut mapper = mapper_definition.clone();
            let mut calls = Vec::new();
            for call in configuration.method_calls().values() {
                let parts = call.as_array();
                let method = parts.and_then(|parts| parts.get(&Key::Int(0)));
                if !method
                    .is_some_and(|method| method.identical(&Value::from("setTypedFieldMapper")))
                {
                    calls.push(call.clone());
                    continue;
                }

                // a mapper configured by the application keeps the first say
                let configured = parts
                    .and_then(|parts| parts.get(&Key::Int(1)))
                    .and_then(Value::as_array)
                    .and_then(|arguments| arguments.get(&Key::Int(0)))
                    .cloned()
                    .unwrap_or_default();
                mapper = Definition::new(
                    Some(CHAIN_TYPED_FIELD_MAPPER),
                    PhpArray::list([configured, Value::from(mapper_definition.clone())]),
                );
            }

            calls.push(Value::from(php_array![
                "setTypedFieldMapper",
                PhpArray::list([Value::from(mapper)])
            ]));
            configuration.set_method_calls(&PhpArray::list(calls))?;
        }

        Ok(())
    }
}
