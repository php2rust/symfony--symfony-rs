//! Port of Symfony\Component\Validator\DependencyInjection\AddConstraintValidatorsPass.php:
//! gives `validator.validator_factory` a service locator of the services
//! tagged `validator.constraint_validator`, by class and by alias.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator DependencyInjection/AddConstraintValidatorsPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `class AddConstraintValidatorsPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AddConstraintValidatorsPass;

impl AddConstraintValidatorsPass {
    /// `AddConstraintValidatorsPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\DependencyInjection\\AddConstraintValidatorsPass";

    /// `new AddConstraintValidatorsPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for AddConstraintValidatorsPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("validator.validator_factory") {
            return Ok(());
        }

        let mut validators = PhpArray::new();
        for (id, attributes) in container
            .find_tagged_service_ids("validator.constraint_validator", true)?
            .iter()
        {
            let definition = container.get_definition(id)?;

            if let Some(alias) = super::first_tag_attribute(attributes, "alias") {
                validators.insert(super::key_of(&alias), Value::from(Reference::new(id)));
            }

            validators.insert(
                Key::from(definition.class().unwrap_or_default()),
                Value::from(Reference::new(id)),
            );
        }

        let locator = ServiceLocatorTagPass::register(container, &validators, None)?;
        container
            .get_definition("validator.validator_factory")?
            .replace_argument(0, Value::from(locator))?;
        Ok(())
    }
}
