//! What `PhpDumper` (`Dumper/PhpDumper.php`) refuses to write, and so what
//! a dumped container can hold: one set of rules for the two things that
//! stand for it here, `ContainerBuilder::dump()` and the Rust emitter
//! (`symfony-di-emitter`, which also refuses what its XML form lacks).
//!
//! Recorded in `tests/data/dumped_container.json`. In a parameter,
//! `PhpDumper` writes an object with `var_export()`, and loading the dump
//! calls `__set_state()` of its class: a `stdClass` comes back, another
//! object fails with PHP's `Error`, which is given here when the
//! container is dumped. A class that has the method (`DateTime`) is
//! refused too. The class and method names `PhpDumper` checks as PHP
//! code are not checked: no code is written.
//!
//! Upstream: none

use std::collections::HashSet;
use std::hash::BuildHasher;

use php_value::object::{EnumCase, StdClass};
use php_value::{Key, PhpArray, PhpString, Value};

use crate::argument::{AbstractArgument, Argument};
use crate::container_builder::ContainerBuilder;
use crate::definition::Definition;
use crate::dumper::expression_text;
use crate::exception::{Error, ErrorKind, Result};
use crate::object::downcast;
use crate::reference::{Parameter, Reference, Variable};

/// `dump()` takes a compiled container only.
pub fn ensure_compiled(container: &ContainerBuilder) -> Result<()> {
    if container.is_compiled() {
        Ok(())
    } else {
        Err(Error::logic("Cannot dump an uncompiled container."))
    }
}

/// The error of an object or a resource that is none of the component's.
pub fn object_error(value: &Value) -> Error {
    Error::runtime(format!(
        "Unable to dump a service container if a parameter is an object or a resource, got \"{}\".",
        value.debug_type()
    ))
}

/// Adds the env vars that `text` names as `%env(NAME)%` to `used`.
pub fn add_used_envs<S: BuildHasher>(text: &str, used: &mut HashSet<String, S>) {
    let mut rest = text;
    while let Some((_, after)) = rest.split_once("%env(") {
        let Some((name, after)) = after.split_once(")%") else {
            break;
        };
        used.insert(name.to_owned());
        rest = after;
    }
}

/// An env var that neither the compiler nor the dump (`used`) met is an
/// error.
pub fn ensure_envs_used<S: BuildHasher>(
    container: &ContainerBuilder,
    used: &HashSet<String, S>,
) -> Result<()> {
    let unused: Vec<String> = container
        .env_counters()
        .iter()
        .filter(|(env, count)| **count == 0 && !used.contains(*env))
        .map(|(env, _)| env.to_owned())
        .collect();
    if unused.is_empty() {
        return Ok(());
    }
    Err(Error::env_parameter(
        &unused,
        Some(
            "Environment variables \"%s\" are never used. Please, check your container's configuration.",
        ),
    ))
}

/// Refuses what `PhpDumper::dump()` refuses of `container`, with its
/// errors.
pub(crate) fn check(container: &ContainerBuilder) -> Result<()> {
    ensure_compiled(container)?;
    let mut checker = Checker {
        container,
        used_envs: HashSet::new(),
        checked: HashSet::new(),
    };
    for (name, value) in container.get_parameter_bag().all().iter() {
        if let Key::Str(name) = name {
            let resolved = container.env_placeholders_to_names(name);
            if resolved.as_bytes() != name.as_bytes() {
                return Err(Error::invalid_argument(format!(
                    "Parameter name cannot use env parameters: \"{}\".",
                    resolved.to_string_lossy()
                )));
            }
        }
        checker.parameter(value, "/0")?;
    }

    // addServices(): by id
    let mut definitions: Vec<_> = container.get_definitions().iter().collect();
    definitions.sort_unstable_by_key(|(id, _)| *id);
    for (_, definition) in definitions {
        if !definition.is_synthetic() {
            checker.definition(definition, false)?;
        }
    }
    ensure_envs_used(container, &checker.used_envs)
}

struct Checker<'a> {
    container: &'a ContainerBuilder,
    used_envs: HashSet<String>,
    /// The inline definitions checked, and whether inside an argument
    /// object.
    checked: HashSet<(usize, bool)>,
}

impl Checker<'_> {
    fn text(&mut self, text: &PhpString) {
        let named = self.container.env_placeholders_to_names(text);
        add_used_envs(&named.to_string_lossy(), &mut self.used_envs);
    }

    fn key(&mut self, key: &Key) {
        if let Key::Str(key) = key {
            self.text(key);
        }
    }

    /// `exportParameters()`.
    fn parameter(&mut self, value: &Value, path: &str) -> Result<()> {
        let refused = |what: &str| {
            Err(Error::invalid_argument(format!(
                "You cannot dump a container with parameters that contain {what}"
            )))
        };
        match value {
            Value::Array(array) => self.parameters(array, path)?,
            Value::String(text) => self.text(text),
            Value::Resource(_) => return Err(object_error(value)),
            Value::Object(object) => {
                if Argument::from_value(value).is_some() {
                    return refused(&format!(
                        "special arguments. \"{}\" found in \"{path}\".",
                        value.debug_type()
                    ));
                }
                if let Some(variable) = Variable::from_value(value) {
                    return refused(&format!(
                        "variable references. Variable \"{}\" found in \"{path}\".",
                        variable.name()
                    ));
                }
                if let Some(definition) = Definition::from_value(value) {
                    return refused(&format!(
                        "service definitions. Definition for \"{}\" found in \"{path}\".",
                        definition.class().unwrap_or_default()
                    ));
                }
                if let Some(reference) = Reference::from_value(value) {
                    return refused(&format!(
                        "references to other services (reference to service \"{}\" found in \"{path}\").",
                        reference.id()
                    ));
                }
                if let Some(expression) = expression_text(value) {
                    return refused(&format!(
                        "expressions. Expression \"{}\" found in \"{path}\".",
                        expression.to_string_lossy()
                    ));
                }
                if let Some(object) = downcast::<StdClass>(value) {
                    self.parameters(&php_value::PhpObject::properties(object), path)?;
                } else if downcast::<EnumCase>(value).is_none() {
                    return Err(Error::new(
                        ErrorKind::Other("Error".to_owned()),
                        format!("Call to undefined method {}::__set_state()", object.class()),
                    ));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn parameters(&mut self, parameters: &PhpArray, path: &str) -> Result<()> {
        for (key, value) in parameters.iter() {
            self.key(key);
            let name = String::from_utf8_lossy(&key.bytes()).into_owned();
            self.parameter(value, &format!("{path}/{name}"))?;
        }
        Ok(())
    }

    /// `addNewInstance()` and what `addService()` writes around it.
    /// Inside an argument object, a definition is written as one
    /// expression.
    fn definition(&mut self, definition: &Definition, in_argument: bool) -> Result<()> {
        // written as `throw new RuntimeException()`
        if definition.has_errors() {
            return Ok(());
        }
        if let Value::Object(object) = definition.to_value()
            && !self
                .checked
                .insert((crate::object::address(&object), in_argument))
        {
            return Ok(());
        }
        let (calls, properties) = (definition.method_calls(), definition.properties());
        let (factory, configurator) = (definition.factory(), definition.configurator());
        if in_argument {
            let unwritable = [
                (!calls.is_empty(), "have method calls"),
                (!properties.is_empty(), "have properties"),
                (!configurator.is_null(), "have a configurator"),
            ];
            if let Some((_, what)) = unwritable.iter().find(|(found, _)| *found) {
                return Err(Error::runtime(format!(
                    "Cannot dump definitions which {what}."
                )));
            }
        }
        let class = definition.class();
        if class.is_none() && !factory.is_truthy() {
            return Err(Error::runtime(
                "Cannot dump definitions which have no class nor factory.",
            ));
        }
        if let Some(class) = class {
            self.text(&PhpString::from(class));
        }
        for values in [definition.arguments(), properties, calls] {
            self.values(&values, in_argument)?;
        }
        self.value(&factory, in_argument)?;
        self.value(&configurator, in_argument)
    }

    fn values(&mut self, values: &PhpArray, in_argument: bool) -> Result<()> {
        for (key, value) in values.iter() {
            self.key(key);
            self.value(value, in_argument)?;
        }
        Ok(())
    }

    /// `dumpValue()`.
    fn value(&mut self, value: &Value, in_argument: bool) -> Result<()> {
        match value {
            Value::Array(array) => return self.values(array, in_argument),
            Value::String(text) => self.text(text),
            Value::Resource(_) => return Err(object_error(value)),
            Value::Object(_) => {
                if let Some(argument) = Argument::from_value(value) {
                    if let Argument::EnvClosure(argument) = &argument {
                        self.text(&PhpString::from(argument.value()));
                    }
                    return self.values(&argument.values(), true);
                }
                if let Some(definition) = Definition::from_value(value) {
                    return self.definition(&definition, in_argument);
                }
                if let Some(argument) = AbstractArgument::from_value(value) {
                    return Err(Error::runtime(argument.text_with_context()));
                }
                if let Some(expression) = expression_text(value) {
                    self.text(&expression);
                } else if Reference::from_value(value).is_none()
                    && Parameter::from_value(value).is_none()
                    && Variable::from_value(value).is_none()
                    && downcast::<EnumCase>(value).is_none()
                {
                    return Err(object_error(value));
                }
            }
            _ => {}
        }
        Ok(())
    }
}
