//! Port of Symfony\Component\HttpKernel\DependencyInjection\RemoveEmptyControllerArgumentLocatorsPass.php:
//! drops the controller argument locators that ended up empty, and the
//! actions that are called at instantiation.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DependencyInjection/RemoveEmptyControllerArgumentLocatorsPass.php

use php2rs_compatibility_tools::value::{Key, Value};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `class RemoveEmptyControllerArgumentLocatorsPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveEmptyControllerArgumentLocatorsPass;

impl RemoveEmptyControllerArgumentLocatorsPass {
    /// `RemoveEmptyControllerArgumentLocatorsPass::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\DependencyInjection\\RemoveEmptyControllerArgumentLocatorsPass";

    /// `new RemoveEmptyControllerArgumentLocatorsPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `(string) $argumentRef->getValues()[0]`.
fn locator_id(argument_ref: &Value) -> String {
    ServiceClosureArgument::from_value(argument_ref)
        .and_then(|a| a.values().get(&Key::Int(0)).cloned())
        .and_then(|v| Reference::from_value(&v).map(ToString::to_string))
        .unwrap_or_default()
}

impl CompilerPassInterface for RemoveEmptyControllerArgumentLocatorsPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let controller_locator =
            container.find_definition("argument_resolver.controller_locator")?;
        let original = controller_locator.argument(0)?;
        let mut controllers = original.as_array().cloned().unwrap_or_default();

        for (controller, argument_ref) in original.as_array().cloned().unwrap_or_default().iter() {
            let mut argument_locator = container.get_definition(&locator_id(argument_ref))?;

            let factory = argument_locator.factory();
            if factory.is_truthy() {
                let first = factory
                    .as_array()
                    .and_then(|f| f.get(&Key::Int(0)).cloned())
                    .unwrap_or_default();
                let id = Reference::from_value(&first)
                    .map_or_else(|| string(&first), ToString::to_string);
                argument_locator = container.get_definition(&id)?;
            }

            let controller = String::from_utf8_lossy(&controller.bytes()).into_owned();
            let reason = if argument_locator.argument(0)?.is_truthy() {
                // any methods listed for call-at-instantiation cannot be actions
                let (id, action) = controller
                    .split_once("::")
                    .unwrap_or((controller.as_str(), ""));
                let action = action.split("::").next().unwrap_or_default();

                if container.has_alias(id) {
                    continue;
                }

                let controller_def = container.get_definition(id)?;
                let called = controller_def.method_calls().values().find_map(|call| {
                    let method = call.as_array()?.get(&Key::Int(0)).map(string)?;
                    method.eq_ignore_ascii_case(action).then_some(method)
                });
                let Some(_) = called else {
                    // see Symfony\Component\HttpKernel\Controller\ContainerControllerResolver
                    controllers.insert(format!("{id}:{action}").as_str(), argument_ref.clone());

                    if action == "__invoke" {
                        controllers.insert(id, argument_ref.clone());
                    }
                    continue;
                };
                format!(
                    "Removing method \"{action}\" of service \"{id}\" from controller candidates: the method is called at instantiation, thus cannot be an action."
                )
            } else {
                // remove empty argument locators
                format!(
                    "Removing service-argument resolver for controller \"{controller}\": no corresponding services exist for the referenced types."
                )
            };

            controllers.remove(&Key::from(controller.as_str()));
            container.log(Self::CLASS, &reason)?;
        }

        controller_locator.replace_argument(0, Value::Array(controllers))?;
        Ok(())
    }
}
