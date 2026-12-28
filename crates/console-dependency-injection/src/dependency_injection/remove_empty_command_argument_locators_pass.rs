//! Port of Symfony\Component\Console\DependencyInjection\RemoveEmptyCommandArgumentLocatorsPass.php:
//! removes the empty service locators registered for the commands'
//! service value resolver.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console DependencyInjection/RemoveEmptyCommandArgumentLocatorsPass.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::array::Key;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, ErrorKind, Result};

use crate::id_of;

/// `RemoveEmptyCommandArgumentLocatorsPass`.
#[derive(Debug, Clone, Default)]
pub struct RemoveEmptyCommandArgumentLocatorsPass;

impl RemoveEmptyCommandArgumentLocatorsPass {
    /// `RemoveEmptyCommandArgumentLocatorsPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\DependencyInjection\\RemoveEmptyCommandArgumentLocatorsPass";

    /// `new RemoveEmptyCommandArgumentLocatorsPass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `$definition->getFactory()[0]` when the definition has a factory: the
/// definition of the service the factory is called on.
fn through_factory(container: &ContainerBuilder, definition: Definition) -> Result<Definition> {
    let factory = definition.factory();
    if !factory.is_truthy() {
        return Ok(definition);
    }
    let first = match &factory {
        Value::Array(a) => a.get(&Key::Int(0)).cloned().unwrap_or(Value::Null),
        // A string factory: `'f'[0]`.
        v => Value::from(id_of(v).chars().next().map_or_default(String::from)),
    };
    container.get_definition(&id_of(&first))
}

impl CompilerPassInterface for RemoveEmptyCommandArgumentLocatorsPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("console.argument_resolver.service") {
            return Ok(());
        }

        let service_resolver_def = container.get_definition("console.argument_resolver.service")?;
        let command_locator_ref = service_resolver_def.argument(0)?;

        if !command_locator_ref.is_truthy() {
            return Ok(());
        }

        let command_locator = container.get_definition(&id_of(&command_locator_ref))?;
        let command_locator = through_factory(container, command_locator)?;

        let commands = command_locator.argument(0)?;
        let Value::Array(mut commands) = commands else {
            return Err(Error::new(
                ErrorKind::Other("Warning".to_string()),
                format!(
                    "foreach() argument must be of type array|object, {} given",
                    commands.debug_type()
                ),
            ));
        };

        let entries: Vec<(Key, Value)> = commands
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (command_name, argument_ref) in entries {
            let values =
                ServiceClosureArgument::from_value(&argument_ref).map_or_default(|a| a.values());
            let argument_id = values.get(&Key::Int(0)).map_or_default(id_of);
            let argument_locator = container.get_definition(&argument_id)?;
            let argument_locator = through_factory(container, argument_locator)?;

            if !argument_locator.argument(0)?.is_truthy() {
                let name = match &command_name {
                    Key::Int(i) => i.to_string(),
                    Key::Str(s) => s.to_string_lossy().into_owned(),
                };
                let reason = format!(
                    "Removing service-argument resolver for command \"{name}\": no corresponding services exist for the referenced types."
                );
                commands.remove(&command_name);
                container.log(Self::CLASS, &reason)?;
            }
        }

        command_locator.replace_argument(0, Value::Array(commands))?;
        Ok(())
    }
}
