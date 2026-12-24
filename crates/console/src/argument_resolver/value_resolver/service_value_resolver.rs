//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\ServiceValueResolver.php:
//! a command argument from the command's service locator (keyed by the
//! command name, as `RegisterCommandArgumentLocatorsPass` builds it), or a
//! service of the parameter's class.
//!
//! The locator is any object that is a `Psr\Container\ContainerInterface`
//! and answers `has()` and `get()` (as the dependency-injection
//! `ServiceLocator` does): console does not depend on the container.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/ServiceValueResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::{Thrown, Value};
use psr_container::{CONTAINER_INTERFACE, ContainerInterface};

use super::value_resolver_interface::ValueResolverInterface;
use crate::argument_resolver::argument_resolver::near_miss;
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::{ConsoleError, Result};
use crate::input::input::Input;

/// `ServiceValueResolver`.
#[derive(Clone)]
pub struct ServiceValueResolver {
    container: Arc<dyn ContainerInterface>,
}

impl std::fmt::Debug for ServiceValueResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServiceValueResolver")
            .finish_non_exhaustive()
    }
}

impl ServiceValueResolver {
    /// `ServiceValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\ServiceValueResolver";

    /// `new ServiceValueResolver($container)`.
    pub fn new(container: Arc<dyn ContainerInterface>) -> Self {
        Self { container }
    }
}

/// `$value instanceof $class`, with the object's own class.
fn is_instance_of(value: &Value, class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    value.as_object().is_some_and(|object| {
        object.class().eq_ignore_ascii_case(class) || object.instance_of(class)
    })
}

/// `$locator->$method($name)`.
fn call(locator: &Value, method: &str, name: &str) -> std::result::Result<Value, Thrown> {
    let Some(object) = locator.as_object() else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                locator.debug_type()
            ),
            0,
        ));
    };
    object
        .call_method(method, &[Value::string(name)])
        .unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!("Call to undefined method {}::{method}()", object.class()),
                0,
            ))
        })
}

/// `str_replace($search, $replace, $subject)`.
fn str_replace(subject: &str, search: &str, replace: &str) -> String {
    if search.is_empty() {
        return subject.to_owned();
    }
    subject.replace(search, replace)
}

/// `preg_replace('/service "\.service_locator\.[^"]++"/', $replace, $subject)`.
fn replace_locator_ids(subject: &str, replace: &str) -> String {
    const PREFIX: &str = "service \".service_locator.";
    let mut out = String::with_capacity(subject.len());
    let mut rest = subject;
    while let Some(i) = rest.find(PREFIX) {
        let after = &rest[i + PREFIX.len()..];
        // `[^"]++` then `"`: one or more non-quotes, then the quote.
        match after.find('"') {
            Some(end) if end > 0 => {
                out.push_str(&rest[..i]);
                out.push_str(replace);
                rest = &after[end + 1..];
            }
            _ => {
                out.push_str(&rest[..=i]);
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

impl ValueResolverInterface for ServiceValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        // the "command" argument is normalized to the resolved command name by Command::run(),
        // while getFirstArgument() may return an abbreviation or an alias of it
        let command = if input.has_argument("command") {
            input.get_argument("command")?
        } else {
            Value::Null
        };
        let command = if command.is_null() {
            input.get_first_argument()?.unwrap_or(Value::Null)
        } else {
            command
        };
        let command = command
            .is_truthy()
            .then(|| command.to_php_string())
            .flatten()
            .map(|c| c.to_string_lossy().into_owned());

        if let Some(command) = command
            && self.container.has(command.as_bytes())
        {
            let locator = self
                .container
                .get(command.as_bytes())
                .map_err(|e| ConsoleError::Thrown(Thrown::new("Error", e.to_string(), 0)))?;
            if is_instance_of(&locator, CONTAINER_INTERFACE)
                && call(&locator, "has", argument_name)
                    .map_err(ConsoleError::Thrown)?
                    .is_truthy()
            {
                return match call(&locator, "get", argument_name) {
                    Ok(value) => Ok(vec![value]),
                    Err(e) => {
                        let original = e.message.to_string_lossy().into_owned();
                        let what = format!("argument ${argument_name}");
                        let message =
                            str_replace(&original, &format!("service \"{argument_name}\""), &what);
                        let what = format!("{what} of command \"{command}\"");
                        let mut message = replace_locator_ids(&message, &what);

                        if original == message {
                            message = format!("Cannot resolve {what}: {message}");
                        }

                        Err(near_miss(message))
                    }
                };
            }
        }

        // A `\ReflectionNamedType` that is not built in.
        let Some(type_name) = member
            .get_type_name()
            .filter(|t| !php_value::reflection::Type::named(t).is_builtin())
        else {
            return Ok(Vec::new());
        };

        if !self.container.has(type_name.as_bytes()) {
            return Ok(Vec::new());
        }

        let service = self.container.get(type_name.as_bytes()).map_err(|e| {
            near_miss(format!(
                "Cannot resolve parameter \"${argument_name}\" of type \"{type_name}\": {e}"
            ))
        })?;

        if !is_instance_of(&service, type_name) {
            let message = format!(
                "Service \"{type_name}\" exists in the container but is not an instance of \"{type_name}\"."
            );
            return Err(near_miss(format!(
                "Cannot resolve parameter \"${argument_name}\" of type \"{type_name}\": {message}"
            )));
        }

        Ok(vec![service])
    }
}
