//! symfony/console's `DependencyInjection` namespace: the compiler passes that register
//! console commands and argument value resolvers on a container, and
//! [`register_classes`], what PHP's autoloader knows of this package's
//! classes, for a container's class registry.
//!
//! The passes work on symfony-dependency-injection's `ContainerBuilder`,
//! which runs no PHP: a class is its class metadata, and
//! `#[AsCommand]` is read from the metadata's attribute arguments
//! ([`as_command_from_attribute`]).
//!
//! It is a crate of its own, not a feature of symfony-console as upstream
//! ships it: symfony-dependency-injection depends on symfony-config, which
//! depends on symfony-yaml, whose `lint:yaml` command depends on
//! symfony-console, and Cargo refuses that cycle even through optional
//! dependencies.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod application_container;
pub mod application_object;
pub mod command_loader;
pub mod console_bundle;
pub mod console_config;
pub mod dependency_injection;
pub mod event_listener;
pub mod lazy_command;
pub mod services;

pub use console_bundle::{CONSOLE_BUNDLE, ConsoleBundle};
pub use dependency_injection::{
    AddConsoleCommandPass, ConsoleArgumentValueResolverPass, RegisterCommandArgumentLocatorsPass,
    RemoveEmptyCommandArgumentLocatorsPass,
};
use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::attribute::as_targeted_value_resolver::AsTargetedValueResolver;
use symfony_console::completion::suggestion::Suggestion;
use symfony_console::input::input_option::InputOption;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry,
};
use symfony_dependency_injection::compiler::Pass;
use symfony_dependency_injection::{Error, ErrorKind, Result};

/// `Symfony\Component\EventDispatcher\EventSubscriberInterface`.
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";

/// `Command::class`.
pub const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
/// `AsCommand::class`.
pub const AS_COMMAND: &str = "Symfony\\Component\\Console\\Attribute\\AsCommand";
const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// `ValueResolverInterface::class`.
pub const VALUE_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\ValueResolverInterface";

/// `#[\Attribute(\Attribute::TARGET_CLASS)]`.
const TARGET_CLASS: i64 = 1;

/// `#[\Attribute(\Attribute::TARGET_CLASS | \Attribute::TARGET_METHOD)]`.
const AS_COMMAND_TARGETS: i64 = 1 | 4;

/// Declares to `registry` this package's classes that a container build
/// uses, as PHP's autoloader finds them: `Command`, the compiler passes
/// (whose constructors give the pass, for `new $class()`) and
/// `#[AsCommand]` (whose constructor gives the attribute object), and
/// `console.argument_resolver` and its value resolvers
/// ([`services::register_classes`]).
/// `new Command(?string $name = null)`, as a container creates the
/// command of an invokable service (its code comes from `setCode()`).
fn new_command(arguments: &PhpArray) -> Result<Value> {
    let name = arguments
        .get(&Key::Int(0))
        .or_else(|| arguments.get(&Key::from("name")))
        .and_then(Value::to_php_string)
        .map(|name| name.to_string_lossy().into_owned());
    let command = symfony_console::command::command::Command::new(name.as_deref(), None)
        .map_err(|e| lazy_command::container_error(&e))?;
    Ok(symfony_console::application::SharedCommand::new(command).to_value())
}

/// `new Suggestion($value, $description = '')`, as a container creates a
/// suggested value of an option.
#[expect(clippy::unnecessary_wraps, reason = "a constructor of the registry")]
fn new_suggestion(arguments: &PhpArray) -> Result<Value> {
    let text = |position: i64, name: &str| {
        arguments
            .get(&Key::Int(position))
            .or_else(|| arguments.get(&Key::from(name)))
            .and_then(Value::to_php_string)
            .map_or_default(|s| s.to_string_lossy().into_owned())
    };
    Ok(Value::new_object(Suggestion::new(
        text(0, "value"),
        text(1, "description"),
    )))
}

pub fn register_classes(registry: &mut ClassRegistry) {
    registry.add_class(ClassMetadata::class(COMMAND).with_constructor(new_command));
    registry.add_class(ClassMetadata::class(Suggestion::CLASS).with_constructor(new_suggestion));
    services::register_classes(registry);
    command_loader::register_classes(registry);
    application_object::register_classes(registry);
    registry.add_implementation(
        ClassMetadata::class(symfony_console::application::LAZY_COMMAND)
            .with_parent(COMMAND)
            .with_constructor(lazy_command::construct),
    );
    registry.add_implementation(
        ClassMetadata::class(console_config::ERROR_LISTENER)
            .with_interfaces(&[EVENT_SUBSCRIBER_INTERFACE])
            .with_method(event_listener::get_subscribed_events_method())
            .with_constructor(event_listener::construct),
    );
    if registry.class(COMPILER_PASS_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(COMPILER_PASS_INTERFACE));
    }
    registry.add_class(
        ClassMetadata::class(AddConsoleCommandPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_constructor(|_| Ok(Pass::new(AddConsoleCommandPass::new()).to_value())),
    );
    registry.add_class(
        ClassMetadata::class(ConsoleArgumentValueResolverPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_constructor(
                |_| Ok(Pass::new(ConsoleArgumentValueResolverPass::new()).to_value()),
            ),
    );
    registry.add_class(
        ClassMetadata::class(RegisterCommandArgumentLocatorsPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_constructor(|_| {
                Ok(Pass::new(RegisterCommandArgumentLocatorsPass::new()).to_value())
            }),
    );
    registry.add_class(
        ClassMetadata::class(RemoveEmptyCommandArgumentLocatorsPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_constructor(|_| {
                Ok(Pass::new(RemoveEmptyCommandArgumentLocatorsPass::new()).to_value())
            }),
    );
    let mut attribute = ClassMetadata::class(AS_COMMAND).with_constructor(|arguments| {
        let attribute = as_command_from_attribute(&AttributeMetadata {
            class: AS_COMMAND.to_string(),
            arguments: arguments.clone(),
        })?;
        let mut vars = PhpArray::new();
        vars.insert("name", Value::from(attribute.name.as_str()));
        vars.insert("description", optional(attribute.description.as_deref()));
        vars.insert("help", optional(attribute.help.as_deref()));
        vars.insert(
            "usages",
            Value::Array(PhpArray::list(
                attribute.usages.iter().map(|u| Value::from(u.as_str())),
            )),
        );
        vars.insert(
            "options",
            Value::Array(PhpArray::list(
                attribute.options.into_iter().map(Value::new_object),
            )),
        );
        Ok(Value::new_object(GenericObject::new(AS_COMMAND, vars)))
    });
    attribute.attributes = vec![AttributeMetadata {
        class: "Attribute".to_string(),
        arguments: PhpArray::list([Value::Int(AS_COMMAND_TARGETS)]),
    }];
    registry.add_class(attribute);

    registry.add_class(ClassMetadata::interface(VALUE_RESOLVER_INTERFACE));
    let mut attribute =
        ClassMetadata::class(AsTargetedValueResolver::CLASS).with_constructor(|arguments| {
            let name = arguments
                .get(&Key::from("name"))
                .or_else(|| arguments.get(&Key::Int(0)))
                .cloned()
                .unwrap_or(Value::Null);
            let mut vars = PhpArray::new();
            vars.insert("name", name);
            Ok(Value::new_object(GenericObject::new(
                AsTargetedValueResolver::CLASS,
                vars,
            )))
        });
    attribute.attributes = vec![AttributeMetadata {
        class: "Attribute".to_string(),
        arguments: PhpArray::list([Value::Int(TARGET_CLASS)]),
    }];
    registry.add_class(attribute);
}

fn optional(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

fn type_error(message: String) -> Error {
    Error::new(ErrorKind::Other("TypeError".to_string()), message)
}

/// The constructor's parameters: name, position, and whether `null` is
/// accepted.
const PARAMETERS: [(&str, &str); 7] = [
    ("name", "string"),
    ("description", "?string"),
    ("aliases", "array"),
    ("hidden", "bool"),
    ("help", "?string"),
    ("usages", "array"),
    ("options", "array"),
];

/// `$reflectionAttribute->newInstance()` of `#[AsCommand(...)]`: the
/// arguments positional or named, `string` and `bool` parameters coerced
/// as PHP's coercive mode does for scalars, anything else a `TypeError`.
pub fn as_command_from_attribute(attribute: &AttributeMetadata) -> Result<AsCommand> {
    let mut values: [Option<Value>; 7] = Default::default();
    for (key, value) in attribute.arguments.iter() {
        let position = match key {
            Key::Int(i) => usize::try_from(*i).ok().filter(|i| *i < PARAMETERS.len()),
            Key::Str(s) => PARAMETERS
                .iter()
                .position(|(name, _)| name.as_bytes() == s.as_bytes()),
        };
        let Some(position) = position else {
            return Err(Error::new(
                ErrorKind::Other("Error".to_string()),
                match key {
                    Key::Str(s) => format!("Unknown named parameter ${}", s.to_string_lossy()),
                    Key::Int(_) => {
                        format!("Too many arguments to function {AS_COMMAND}::__construct()")
                    }
                },
            ));
        };
        values[position] = Some(value.clone());
    }
    let argument_error = |position: usize, value: &Value| {
        let (name, type_) = PARAMETERS[position];
        type_error(format!(
            "{AS_COMMAND}::__construct(): Argument #{} (${name}) must be of type {type_}, {} given",
            position + 1,
            value.value_name()
        ))
    };
    let string = |position: usize| -> Result<Option<String>> {
        match &values[position] {
            None | Some(Value::Null) if position != 0 => Ok(None),
            None => Err(Error::new(
                ErrorKind::Other("ArgumentCountError".to_string()),
                format!(
                    "Too few arguments to function {AS_COMMAND}::__construct(), 0 passed and at least 1 expected"
                ),
            )),
            Some(v @ (Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
                Ok(v.to_php_string().map(|s| s.to_string_lossy().into_owned()))
            }
            Some(v) => Err(argument_error(position, v)),
        }
    };
    let list = |position: usize| -> Result<Vec<String>> {
        match &values[position] {
            None => Ok(Vec::new()),
            Some(Value::Array(a)) => Ok(a
                .values()
                .map(|v| {
                    v.to_php_string()
                        .map_or_default(|s| s.to_string_lossy().into_owned())
                })
                .collect()),
            Some(v) => Err(argument_error(position, v)),
        }
    };
    let name = string(0)?.unwrap_or_default();
    let description = string(1)?;
    let aliases = list(2)?;
    let hidden = match &values[3] {
        None => false,
        Some(v @ (Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_))) => {
            v.is_truthy()
        }
        Some(v) => return Err(argument_error(3, v)),
    };
    let help = string(4)?;
    let usages = list(5)?;
    let options = match &values[6] {
        None => Vec::new(),
        Some(Value::Array(options)) => options
            .values()
            .filter_map(|option| option.as_object()?.downcast_ref::<InputOption>().cloned())
            .collect(),
        Some(v) => return Err(argument_error(6, v)),
    };
    let aliases: Vec<&str> = aliases.iter().map(String::as_str).collect();
    let usages: Vec<&str> = usages.iter().map(String::as_str).collect();
    Ok(AsCommand::with(
        &name,
        description.as_deref(),
        &aliases,
        hidden,
        help.as_deref(),
        &usages,
    )
    .with_options(options))
}

/// `$value ?? null` read from an array: `None` for a missing or null
/// entry.
fn offset(array: &PhpArray, key: &str) -> Option<Value> {
    array
        .get(&Key::from(key))
        .filter(|v| !matches!(v, Value::Null))
        .cloned()
}

/// `(string) $value` of a reference or a string.
fn id_of(value: &Value) -> String {
    if let Some(reference) = symfony_dependency_injection::Reference::from_value(value) {
        return reference.id().to_string();
    }
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}
