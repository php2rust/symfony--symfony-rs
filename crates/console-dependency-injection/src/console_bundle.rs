//! Port of Symfony\Component\Console\ConsoleBundle.php: registers the
//! console's compiler passes and services (`Resources/config/console.php`)
//! and the autoconfiguration of commands and value resolvers.
//!
//! The bundle's directory and `Resources/config/console.php` are embedded
//! files under `vendor://symfony/console` (see
//! [`symfony_finder::embedded`]), so the bundle loads its services as
//! upstream does: through `$configurator->import()`.
//!
//! What PHP decides with `class_exists()` and `interface_exists()` is
//! decided by the container's class registry (the autoloader of a
//! converted application): `AddEventAliasesPass` is added when the
//! registry knows its class (its constructor must give the pass), the
//! dotenv debug command and the error listener are kept when the
//! registry knows their classes. symfony-config has no
//! `ClassExistenceResource`, so `addCompilerPassIfExists()` tracks no
//! resource (see symfony-dependency-injection's `ContainerBuilder`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ConsoleBundle.php

use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_console::attribute::as_targeted_value_resolver::AsTargetedValueResolver;
use symfony_console::console_events;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassRegistry, Reflector,
};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::AttributeConfiguratorReflector;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{IgnoreErrors, PhpFile, SharedContainer};
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, Result};

use crate::console_config::{CONSOLE_PHP, DOTENV_DEBUG_COMMAND, console_php};
use crate::{
    AS_COMMAND, AddConsoleCommandPass, COMMAND, ConsoleArgumentValueResolverPass,
    RegisterCommandArgumentLocatorsPass, RemoveEmptyCommandArgumentLocatorsPass,
    VALUE_RESOLVER_INTERFACE, as_command_from_attribute,
};

/// `ConsoleBundle::class`.
pub const CONSOLE_BUNDLE: &str = "Symfony\\Component\\Console\\ConsoleBundle";

/// The bundle's directory (`__DIR__`), relative to the embedded vendor
/// directory.
const DIR: &str = "symfony/console";

const ADD_EVENT_ALIASES_PASS: &str =
    "Symfony\\Component\\EventDispatcher\\DependencyInjection\\AddEventAliasesPass";
const EVENT_DISPATCHER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface";

/// `class ConsoleBundle extends AbstractBundle`: the subclass's methods;
/// [`ConsoleBundle::bundle`] is `new ConsoleBundle()`.
#[derive(Debug, Clone, Default)]
pub struct ConsoleBundle;

impl ConsoleBundle {
    /// `new ConsoleBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        let dir = symfony_finder::embedded::embed(DIR, b"");
        symfony_finder::embedded::embed(&format!("{DIR}/ConsoleBundle.php"), b"");
        symfony_finder::embedded::embed(CONSOLE_PHP, b"");
        // getPath(): $this->path ??= __DIR__
        AbstractBundle::new(CONSOLE_BUNDLE, Self).with_path(dir)
    }

    /// `#[RequiredBundle(ServicesBundle::class)]`.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

/// `class_exists($class)` (or `interface_exists()` with `interface`)
/// through the class registry.
fn exists(registry: &ClassRegistry, class: &str, interface: bool) -> bool {
    registry.class(class).is_some_and(|c| {
        if interface {
            c.kind == ClassKind::Interface
        } else {
            matches!(c.kind, ClassKind::Class | ClassKind::Enum)
        }
    })
}

/// `addCompilerPassIfExists($container, $class, $arguments)`: `new
/// $class(...$arguments)` through the class's constructor in the
/// registry.
fn add_compiler_pass_if_exists(
    container: &mut ContainerBuilder,
    class: &str,
    arguments: &PhpArray,
) -> Result<()> {
    let registry = container.class_registry();
    if !exists(&registry, class, false) {
        return Ok(());
    }
    let constructor = registry.class(class).and_then(|c| c.constructor.clone());
    let Some(constructor) = constructor else {
        return Err(Error::logic(format!(
            "Instantiating \"{class}\" needs PHP code to run, which this build-time port does not do; the class metadata must give its constructor."
        )));
    };
    let pass = Pass::from_value(&constructor.call(arguments)?).ok_or_else(|| {
        Error::logic(format!(
            "The constructor of \"{class}\" does not give a compiler pass."
        ))
    })?;
    container.add_compiler_pass(pass, PassType::BeforeOptimization, 0)?;
    Ok(())
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

/// `new AsTargetedValueResolver(...)` from the attribute's arguments.
fn as_targeted_value_resolver(attribute: &AttributeMetadata) -> AsTargetedValueResolver {
    let name = attribute
        .arguments
        .get(&Key::from("name"))
        .or_else(|| attribute.arguments.get(&Key::Int(0)))
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned());
    AsTargetedValueResolver::new(name.as_deref())
}

impl ConfigurableInterface for ConsoleBundle {
    /// `AbstractBundle::configure()`: no configuration.
    fn configure(
        &self,
        _definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/ConsoleBundle.php").into_bytes()
    }
}

impl ConfigurableExtensionInterface for ConsoleBundle {
    /// `AbstractBundle::prependExtension()`: nothing.
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        _config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        configurator.import(
            "Resources/config/console.php",
            None,
            IgnoreErrors::Bool(false),
            &Value::Null,
        )?;

        let mut container = container.lock().unwrap_or_else(PoisonError::into_inner);
        container
            .register_for_autoconfiguration(COMMAND)
            .add_tag("console.command", PhpArray::new())
            .add_tag("console.command.service_arguments", PhpArray::new());
        container
            .register_for_autoconfiguration(VALUE_RESOLVER_INTERFACE)
            .add_tag("console.argument_value_resolver", PhpArray::new());
        container.register_attribute_for_autoconfiguration_with_reflector(
            AS_COMMAND,
            Arc::new(
                |definition: &Definition, attribute: &AttributeMetadata, reflector: &Reflector| {
                    let attribute = as_command_from_attribute(attribute)?;
                    let optional = |v: Option<&str>| v.map_or(Value::Null, Value::from);
                    let mut tag_attributes = php_array![
                        "command" => attribute.name.as_str(),
                        "description" => optional(attribute.description.as_deref()),
                        "help" => optional(attribute.help.as_deref()),
                    ];

                    if let Reflector::Method { method, .. } = reflector {
                        tag_attributes.insert("method", Value::from(method.name.as_str()));
                    }

                    definition.add_tag("console.command", tag_attributes);
                    definition.add_tag("console.command.service_arguments", PhpArray::new());
                    Ok(())
                },
            ),
            AttributeConfiguratorReflector::Typed(vec![
                "ReflectionClass".to_string(),
                "ReflectionMethod".to_string(),
            ]),
        );
        container.register_attribute_for_autoconfiguration(
            AsTargetedValueResolver::CLASS,
            Arc::new(
                |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                    let attribute = as_targeted_value_resolver(attribute);
                    let tag = match attribute.name.filter(|n| !n.is_empty() && n != "0") {
                        Some(name) => php_array!["name" => name.as_str()],
                        None => PhpArray::new(),
                    };
                    definition.add_tag("console.targeted_value_resolver", tag);
                    Ok(())
                },
            ),
        );

        let registry = container.class_registry();
        if !exists(&registry, DOTENV_DEBUG_COMMAND, false) {
            container.remove_definition("console.command.dotenv_debug");
        }

        if !exists(&registry, EVENT_DISPATCHER_INTERFACE, true) {
            container.remove_definition("console.error_listener");
        }

        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        vec![(format!("vendor://{CONSOLE_PHP}"), console_php())]
    }
}

impl AbstractBundleSubclass for ConsoleBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        let aliases: PhpArray = console_events::ALIASES
            .iter()
            .map(|(class, name)| (Key::from(*class), Value::from(*name)))
            .collect();
        add_compiler_pass_if_exists(
            container,
            ADD_EVENT_ALIASES_PASS,
            &PhpArray::list([
                Value::Array(aliases),
                Value::Array(PhpArray::new()),
                list(&[
                    console_events::COMMAND,
                    console_events::TERMINATE,
                    console_events::ERROR,
                ]),
            ]),
        )?;
        container.add_compiler_pass(
            Pass::new(RegisterCommandArgumentLocatorsPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(RemoveEmptyCommandArgumentLocatorsPass::new()),
            PassType::BeforeRemoving,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(ConsoleArgumentValueResolverPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(AddConsoleCommandPass::new()),
            PassType::BeforeRemoving,
            0,
        )?;
        Ok(())
    }
}
