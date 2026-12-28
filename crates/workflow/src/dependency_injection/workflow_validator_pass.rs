//! Port of Symfony\Component\Workflow\DependencyInjection\WorkflowValidatorPass.php.
//!
//! `new $validatorClass()` calls the constructor the container's class
//! registry has for the class (see [`super::services`]); the validator
//! and the definition service are the Rust objects behind those values.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow DependencyInjection/WorkflowValidatorPass.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::resource::FileResource;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::service_creator::instantiate;
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, InvalidBehavior, Result};

use super::services::{definition_of, definition_validator_of, to_container};

/// `class WorkflowValidatorPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WorkflowValidatorPass;

impl WorkflowValidatorPass {
    /// `WorkflowValidatorPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Workflow\\DependencyInjection\\WorkflowValidatorPass";

    /// `new WorkflowValidatorPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// PHP's `\LogicException`.
fn logic(message: &str) -> Error {
    Error::new(ErrorKind::Other("LogicException".to_owned()), message)
}

/// `$attribute[$name] ?? null`.
fn attribute<'a>(attribute: &'a PhpArray, name: &str) -> Option<&'a Value> {
    attribute.get(&Key::from(name)).filter(|v| !v.is_null())
}

/// A PHP string's text.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

impl CompilerPassInterface for WorkflowValidatorPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let tagged = container.find_tagged_service_ids("workflow", false)?;
        for (_, attributes) in tagged.iter() {
            for attribute_value in attributes.values() {
                let Some(attributes) = attribute_value.as_array() else {
                    continue;
                };
                let validators = match attribute(attributes, "definition_validators") {
                    Some(Value::Array(validators)) => validators.clone(),
                    Some(other) => PhpArray::list([other.clone()]),
                    None => PhpArray::new(),
                };
                for validator_class in validators.values() {
                    let validator_class = text(validator_class);
                    let reflection = container
                        .get_reflection_class(Some(&validator_class), true)?
                        .ok_or_else(|| {
                            Error::new(
                                ErrorKind::Other("Error".to_owned()),
                                "Call to a member function getFileName() on null",
                            )
                        })?;
                    // A class that the program declares without a file has
                    // nothing to track.
                    if let Some(file) = &reflection.file {
                        let resource = FileResource::new(file.as_bytes()).map_err(|e| {
                            Error::new(
                                ErrorKind::Other(e.class().name().to_string()),
                                String::from_utf8_lossy(e.get_message()).into_owned(),
                            )
                        })?;
                        container.add_resource(Arc::new(resource));
                    }

                    let definition_id = attribute(attributes, "definition_id")
                        .ok_or_else(|| logic("The \"definition_id\" attribute is required."))?;
                    let real_definition = container
                        .get(&text(definition_id), InvalidBehavior::Exception)?
                        .unwrap_or_default();
                    let validator =
                        instantiate(&validator_class, Some(&reflection), &PhpArray::new())?;
                    let name = attribute(attributes, "name")
                        .ok_or_else(|| logic("The \"name\" attribute is required."))?;
                    let validator = definition_validator_of(&validator).ok_or_else(|| {
                        Error::new(
                            ErrorKind::Other("Error".to_owned()),
                            format!("Call to undefined method {validator_class}::validate()"),
                        )
                    })?;
                    let definition = definition_of(&real_definition).ok_or_else(|| {
                        Error::new(
                            ErrorKind::Other("TypeError".to_owned()),
                            format!(
                                "{validator_class}::validate(): Argument #1 ($definition) must be of type Symfony\\Component\\Workflow\\Definition, {} given",
                                real_definition.debug_type()
                            ),
                        )
                    })?;
                    validator
                        .validate(&definition, &text(name))
                        .map_err(|e| to_container(&e))?;
                }
            }
        }
        Ok(())
    }
}
