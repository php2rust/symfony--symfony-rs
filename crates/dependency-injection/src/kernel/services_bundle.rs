//! Port of Symfony\Component\DependencyInjection\Kernel\ServicesBundle.php:
//! provides the core DI infrastructure services (event dispatcher,
//! filesystem, clock, etc.).
//!
//! The bundle's directory and `Resources/config/services.php` are
//! embedded files under `vendor://symfony/dependency-injection/Kernel`
//! (see [`symfony_finder::embedded`]), so the bundle loads its services
//! as upstream does: through `$configurator->import()`.
//!
//! What PHP decides with `class_exists()`, `interface_exists()` and
//! `ContainerBuilder::willBeAvailable()` is decided by the container's
//! class registry (the autoloader of a converted application):
//! - `RegisterListenersPass` (symfony/event-dispatcher, which depends on
//!   this crate) is added when the registry knows its class; the class's
//!   constructor must give the pass ([`Pass::to_value`]).
//! - `#[AsEventListener]` attributes are instantiated through their
//!   class's constructor in the registry, for `get_object_vars()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Kernel/ServicesBundle.php

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};

use super::abstract_bundle::{AbstractBundle, AbstractBundleSubclass};
use super::services_config::{SERVICES_PHP, services_php};
use crate::class_metadata::{AttributeMetadata, ClassRegistry, Reflector};
use crate::compiler::{AddBehaviorDescribingTagsPass, Pass, PassType, ResettableServicePass};
use crate::container_builder::{AttributeConfiguratorReflector, ContainerBuilder};
use crate::container_interface::InvalidBehavior;
use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::extension::ConfigurableExtensionInterface;
use crate::loader::configurator::ContainerConfigurator;
use crate::loader::{IgnoreErrors, PhpFile, SharedContainer, lock};
use crate::reference::Reference;

/// `ServicesBundle::class`.
pub const SERVICES_BUNDLE: &str = "Symfony\\Component\\DependencyInjection\\Kernel\\ServicesBundle";

/// The bundle's directory (`__DIR__`), relative to the embedded vendor
/// directory.
const DIR: &str = "symfony/dependency-injection/Kernel";

const TEST_CASE: &str = "PHPUnit\\Framework\\TestCase";
const PSR_CLOCK_INTERFACE: &str = "Psr\\Clock\\ClockInterface";
const PSR_CONTAINER_INTERFACE: &str = "Psr\\Container\\ContainerInterface";
const PSR_EVENT_DISPATCHER_INTERFACE: &str = "Psr\\EventDispatcher\\EventDispatcherInterface";
const LOGGER_AWARE_INTERFACE: &str = "Psr\\Log\\LoggerAwareInterface";
const CLOCK_INTERFACE: &str = "Symfony\\Component\\Clock\\ClockInterface";
const RESOURCE_CHECKER_INTERFACE: &str = "Symfony\\Component\\Config\\ResourceCheckerInterface";
const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";
const ENV_VAR_LOADER_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\EnvVarLoaderInterface";
const ENV_VAR_PROCESSOR_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\EnvVarProcessorInterface";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const AS_EVENT_LISTENER: &str = "Symfony\\Component\\EventDispatcher\\Attribute\\AsEventListener";
const REGISTER_LISTENERS_PASS: &str =
    "Symfony\\Component\\EventDispatcher\\DependencyInjection\\RegisterListenersPass";
const EVENT_DISPATCHER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface";
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";
const CONTRACTS_EVENT_DISPATCHER_INTERFACE: &str =
    "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface";
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";
const SERVICE_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Contracts\\Service\\ServiceSubscriberInterface";

/// `class ServicesBundle extends AbstractBundle`: the subclass's
/// methods; [`ServicesBundle::bundle`] is `new ServicesBundle()`.
#[derive(Debug, Clone, Default)]
pub struct ServicesBundle;

impl ServicesBundle {
    /// `new ServicesBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        let dir = symfony_finder::embedded::embed(DIR, b"");
        symfony_finder::embedded::embed(&format!("{DIR}/ServicesBundle.php"), b"");
        symfony_finder::embedded::embed(SERVICES_PHP, b"");
        // getPath(): $this->path ??= __DIR__
        AbstractBundle::new(SERVICES_BUNDLE, Self).with_path(dir)
    }
}

/// `new $class()` of a compiler pass the registry knows.
fn new_pass(registry: &ClassRegistry, class: &str) -> Result<Option<Pass>> {
    let Some(metadata) = registry.class(class) else {
        return Ok(None);
    };
    let Some(constructor) = &metadata.constructor else {
        return Err(Error::logic(format!(
            "Instantiating \"{class}\" needs PHP code to run, which this build-time port does not do; the class metadata must give its constructor."
        )));
    };
    let value = constructor.call(&PhpArray::new())?;
    Pass::from_value(&value).map(Some).ok_or_else(|| {
        Error::logic(format!(
            "The constructor of \"{class}\" does not give a compiler pass."
        ))
    })
}

/// `get_object_vars($attribute)` of the attribute's instance, made by its
/// class's constructor in the registry.
fn attribute_vars(registry: &ClassRegistry, attribute: &AttributeMetadata) -> Result<PhpArray> {
    let class = attribute.class.trim_start_matches('\\');
    let constructor = registry.class(class).and_then(|c| c.constructor.clone());
    let Some(constructor) = constructor else {
        return Err(Error::logic(format!(
            "Instantiating the attribute \"{class}\" needs PHP code to run, which this build-time port does not do; the class metadata must give its constructor."
        )));
    };
    match constructor.call(&attribute.arguments)? {
        Value::Object(object) => Ok(object.properties()),
        _ => Err(Error::logic(format!(
            "The constructor of \"{class}\" does not give an object."
        ))),
    }
}

impl ConfigurableInterface for ServicesBundle {
    /// `AbstractBundle::configure()`: no configuration.
    fn configure(
        &self,
        _definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/ServicesBundle.php").into_bytes()
    }
}

impl ConfigurableExtensionInterface for ServicesBundle {
    /// `AbstractBundle::prependExtension()`: nothing.
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn load_extension(
        &self,
        _config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        configurator.import(
            "Resources/config/services.php",
            None,
            IgnoreErrors::Bool(false),
            &Value::Null,
        )?;

        let mut container = lock(container);
        container.register_alias_for_argument(
            "parameter_bag",
            PSR_CONTAINER_INTERFACE,
            None,
            None,
        )?;

        container
            .register_for_autoconfiguration(RESOURCE_CHECKER_INTERFACE)
            .add_tag("config_cache.resource_checker", PhpArray::new());
        container
            .register_for_autoconfiguration(ENV_VAR_LOADER_INTERFACE)
            .add_tag("container.env_var_loader", PhpArray::new());
        container
            .register_for_autoconfiguration(ENV_VAR_PROCESSOR_INTERFACE)
            .add_tag("container.env_var_processor", PhpArray::new());
        container
            .register_for_autoconfiguration(SERVICE_LOCATOR)
            .add_tag("container.service_locator", PhpArray::new());
        container
            .register_for_autoconfiguration(EVENT_DISPATCHER_INTERFACE)
            .add_tag("event_dispatcher.dispatcher", PhpArray::new());
        container
            .register_for_autoconfiguration(RESET_INTERFACE)
            .add_tag("kernel.reset", php_array!["method" => "reset"]);
        container
            .register_for_autoconfiguration(SERVICE_SUBSCRIBER_INTERFACE)
            .add_tag("container.service_subscriber", PhpArray::new());
        container
            .register_for_autoconfiguration(EVENT_SUBSCRIBER_INTERFACE)
            .add_tag("kernel.event_subscriber", PhpArray::new());
        container
            .register_for_autoconfiguration(LOGGER_AWARE_INTERFACE)
            .add_method_call(
                "setLogger",
                PhpArray::list([Value::from(Reference::with_behavior(
                    "logger",
                    InvalidBehavior::Ignore,
                ))]),
                false,
            )?;

        container
            .register_for_autoconfiguration(COMPILER_PASS_INTERFACE)
            .add_tag(
                "container.excluded",
                php_array!["source" => "because it's a compiler pass"],
            );
        container.register_for_autoconfiguration(TEST_CASE).add_tag(
            "container.excluded",
            php_array!["source" => "because it's a test case"],
        );
        container
            .register_for_autoconfiguration("UnitEnum")
            .add_tag(
                "container.excluded",
                php_array!["source" => "because it's an enum"],
            );
        container.register_attribute_for_autoconfiguration(
            "Attribute",
            Arc::new(
                |definition: &Definition, _: &AttributeMetadata, _: &Reflector| {
                    definition.add_tag(
                        "container.excluded",
                        php_array!["source" => "because it's a PHP attribute"],
                    );
                    Ok(())
                },
            ),
        );
        let registry = container.class_registry();
        container.register_attribute_for_autoconfiguration_with_reflector(
            AS_EVENT_LISTENER,
            Arc::new(
                move |definition: &Definition, attribute: &AttributeMetadata, reflector: &Reflector| {
                    let mut tag_attributes = attribute_vars(&registry, attribute)?;
                    if let Reflector::Method { class, method } = reflector {
                        let method_set = tag_attributes
                            .get(&php_value::array::Key::from("method"))
                            .is_some_and(|m| !m.is_null());
                        if method_set {
                            return Err(Error::logic(format!(
                                "AsEventListener attribute cannot declare a method on \"{}::{}()\".",
                                class.name, method.name
                            )));
                        }
                        tag_attributes.insert("method", Value::from(method.name.as_str()));
                    }
                    definition.add_tag("kernel.event_listener", tag_attributes);
                    Ok(())
                },
            ),
            AttributeConfiguratorReflector::Typed(vec![
                "ReflectionClass".to_string(),
                "ReflectionMethod".to_string(),
            ]),
        );

        if !container.will_be_available(
            "symfony/event-dispatcher",
            EVENT_DISPATCHER_INTERFACE,
            &["symfony/dependency-injection"],
        ) {
            container.remove_definition("event_dispatcher");
            container.remove_alias(EVENT_DISPATCHER_INTERFACE);
            container.remove_alias(CONTRACTS_EVENT_DISPATCHER_INTERFACE);
            container.remove_alias(PSR_EVENT_DISPATCHER_INTERFACE);
        }

        // interface_exists(ClockInterface::class)
        let clock_interface = container
            .class_registry()
            .class(CLOCK_INTERFACE)
            .is_some_and(|c| c.is_interface());
        if !clock_interface {
            container.remove_definition("clock");
        }
        if !container.will_be_available(
            "symfony/clock",
            CLOCK_INTERFACE,
            &["symfony/dependency-injection"],
        ) {
            container.remove_alias(CLOCK_INTERFACE);
            container.remove_alias(PSR_CLOCK_INTERFACE);
        }

        if !container.get_parameter("kernel.debug")?.is_truthy() {
            container
                .get_definition("config_cache_factory")?
                .set_arguments(PhpArray::new());
        }

        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        vec![(format!("vendor://{SERVICES_PHP}"), services_php())]
    }
}

impl AbstractBundleSubclass for ServicesBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        let registry = container.class_registry();
        if let Some(pass) = new_pass(&registry, REGISTER_LISTENERS_PASS)? {
            container.add_compiler_pass(pass, PassType::BeforeRemoving, 0)?;
        }
        // Must run before ResolveInstanceofConditionalsPass which consumes and removes the parameter
        container.add_compiler_pass(
            Pass::new(AddBehaviorDescribingTagsPass::new(
                [
                    "container.do_not_inline",
                    "container.service_locator",
                    "container.service_subscriber",
                    "kernel.event_subscriber",
                    "kernel.event_listener",
                    "kernel.reset",
                ]
                .map(String::from)
                .to_vec(),
            )),
            PassType::BeforeOptimization,
            200,
        )?;
        container.add_compiler_pass(
            Pass::new(ResettableServicePass),
            PassType::BeforeOptimization,
            -32,
        )?;
        Ok(())
    }
}
