//! `TwigBundle`'s console commands (`Command/`), and the constructors of
//! the `debug:twig` and `lint:twig` services.
//!
//! Upstream: none

pub mod lint_command;

use std::sync::Arc;

pub use lint_command::LintCommand;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_console::application::SharedCommand;
use symfony_console::command::command::Command;
use symfony_console::exception::ConsoleError;
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::object::downcast;
use symfony_http_kernel::services::FileLinkFormatterObject;
use symfony_twig_bridge::command::debug_command::{self, DebugCommand};
use symfony_twig_bridge::service::EnvironmentObject;

use crate::services::{add, argument, string};

/// The `$twig` argument of a command.
fn twig(arguments: &PhpArray, class: &str) -> Result<Arc<EnvironmentObject>, Error> {
    let given = argument(arguments, 0, "twig").cloned().unwrap_or_default();
    EnvironmentObject::of(&given).ok_or_else(|| {
        Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{class}::__construct(): Argument #1 ($twig) must be of type Twig\\Environment, {} given",
                given.debug_type()
            ),
        )
    })
}

fn service(command: Result<Command, ConsoleError>) -> Result<Value, Error> {
    let command =
        command.map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
    Ok(SharedCommand::new(command).to_value())
}

/// The names and the paths of `$bundlesMetadata`.
fn bundle_paths(metadata: &PhpArray) -> Vec<(String, String)> {
    let path_of = |bundle: &Value| {
        let path = bundle
            .as_array()?
            .get(&Key::from("path"))?
            .to_php_string()?;
        Some(path.to_string_lossy().into_owned())
    };
    metadata
        .iter()
        .filter_map(|(name, bundle)| {
            let name = name.to_value().to_php_string()?;
            Some((name.to_string_lossy().into_owned(), path_of(bundle)?))
        })
        .collect()
}

/// The values of an iterable argument (a `RewindableGenerator` or an
/// array).
fn iterable(value: &Value) -> Result<Vec<Value>, Error> {
    if let Some(generator) = downcast::<RewindableGenerator>(value) {
        return generator
            .get_iterator()
            .map(|pair| pair.map(|(_, value)| value))
            .collect();
    }
    let array = value.as_array();
    Ok(array.map_or_default(|array| array.values().cloned().collect()))
}

/// Declares to `registry` the constructors of `debug:twig` and
/// `lint:twig`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, debug_command::CLASS, |arguments| {
        let bundles = argument(arguments, 2, "bundlesMetadata").and_then(Value::as_array);
        let formatter = argument(arguments, 4, "fileLinkFormatter")
            .and_then(Value::as_object)
            .and_then(|object| object.downcast_ref::<FileLinkFormatterObject>())
            .map(|formatter| formatter.0.clone());
        let command = DebugCommand::new(
            twig(arguments, debug_command::CLASS)?,
            string(arguments, 1, "projectDir"),
            bundles.map_or_default(bundle_paths),
            string(arguments, 3, "twigDefaultPath"),
            formatter,
        );
        let command = match argument(arguments, 5, "loaders") {
            None | Some(Value::Null) => command,
            Some(loaders) => command.with_loaders(iterable(loaders)?),
        };
        service(DebugCommand::command(None, command))
    });
    add(registry, lint_command::CLASS, |arguments| {
        let patterns = argument(arguments, 1, "namePatterns")
            .and_then(Value::as_array)
            .map(|patterns| {
                let patterns = patterns.values().filter_map(Value::to_php_string);
                patterns
                    .map(|pattern| pattern.to_string_lossy().into_owned())
                    .collect()
            });
        service(LintCommand::command(
            twig(arguments, lint_command::CLASS)?,
            patterns,
        ))
    });
}
