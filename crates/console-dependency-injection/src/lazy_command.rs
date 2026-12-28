//! `LazyCommand` as a container builds it (`AddConsoleCommandPass`
//! registers one per command with a description): the class's
//! constructor for a class registry, `new LazyCommand($name, $aliases,
//! $description, $isHidden, $commandFactory, $isEnabled)`, whose factory
//! is the container's service closure of the real command.
//!
//! Upstream: symfony/console Command/LazyCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::{LAZY_COMMAND, SharedCommand};
use symfony_console::exception::ConsoleError;
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::{Error, ErrorKind, Result};

/// A dependency-injection exception as the console's.
pub fn console_error(error: &Error) -> ConsoleError {
    ConsoleError::thrown_at(
        &error.class(),
        &error.message(),
        error.code(),
        error.previous().map(console_error),
        None,
    )
}

/// A console exception as the container's.
pub(crate) fn container_error(error: &ConsoleError) -> Error {
    Error::new(ErrorKind::Other(error.class().to_owned()), error.message())
}

fn type_error(position: usize, name: &str, expected: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{LAZY_COMMAND}::__construct(): Argument #{position} (${name}) must be of type {expected}, {} given",
            given.value_name()
        ),
    )
}

fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `new LazyCommand(...)`, from a container's arguments.
///
/// # Errors
///
/// A `TypeError` for an argument of the wrong type, or the invalid name
/// the command refuses.
pub fn construct(arguments: &PhpArray) -> Result<Value> {
    let argument = |position: i64, name: &str| {
        arguments
            .get(&Key::Int(position))
            .or_else(|| arguments.get(&Key::from(name)))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let name = argument(0, "name");
    if !matches!(name, Value::String(_)) {
        return Err(type_error(1, "name", "string", &name));
    }
    let Value::Array(aliases) = argument(1, "aliases") else {
        return Err(type_error(2, "aliases", "array", &argument(1, "aliases")));
    };
    let aliases: Vec<String> = aliases.values().map(string).collect();
    let description = string(&argument(2, "description"));
    let is_hidden = argument(3, "isHidden").is_truthy();
    let factory = argument(4, "commandFactory");
    let Some(closure) = Closure::from_value(&factory).cloned() else {
        return Err(type_error(5, "commandFactory", "Closure", &factory));
    };
    let is_enabled = match argument(5, "isEnabled") {
        Value::Null if arguments.get(&Key::Int(5)).is_some() => None,
        Value::Null => Some(true),
        value => Some(value.is_truthy()),
    };

    let command_factory = Arc::new(move || {
        let command = closure.invoke(&[]).map_err(|e| console_error(&e))?;
        SharedCommand::from_value(&command).ok_or_else(|| {
            ConsoleError::Thrown(Thrown::new(
                "TypeError",
                format!(
                    "{LAZY_COMMAND}::getCommand(): Return value must be of type Symfony\\Component\\Console\\Command\\Command, {} returned",
                    command.value_name()
                ),
                0,
            ))
        })
    });
    let command = SharedCommand::lazy(
        &string(&name),
        &aliases,
        &description,
        is_hidden,
        command_factory,
        is_enabled,
    )
    .map_err(|e| container_error(&e))?;
    Ok(command.to_value())
}
