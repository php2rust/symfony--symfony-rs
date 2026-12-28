//! Port of `SchedulerBundle.php`: the schedules, their transports and the `debug:scheduler` command
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler SchedulerBundle.php

mod scheduler_config;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject as _, Thrown, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, config, import};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, Reflector};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::AttributeConfiguratorReflector;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Definition, Error, ErrorKind, Result};

use crate::attribute::{AsCronTask, AsPeriodicTask, AsSchedule};
use crate::dependency_injection::AddScheduleMessengerPass;

/// `SchedulerBundle::class`.
pub const SCHEDULER_BUNDLE: &str = "Symfony\\Component\\Scheduler\\SchedulerBundle";
const CONSOLE_BUNDLE: &str = "Symfony\\Component\\Console\\ConsoleBundle";
const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/scheduler",
    class_file: "SchedulerBundle.php",
    configs: &[(
        "Resources/config/scheduler.php",
        scheduler_config::configure,
    )],
};

/// `class SchedulerBundle extends AbstractBundle`: the subclass's methods;
/// [`SchedulerBundle::bundle`] is `new SchedulerBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SchedulerBundle;

impl SchedulerBundle {
    /// `new SchedulerBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(SCHEDULER_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(CONSOLE_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for SchedulerBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    .can_be_disabled(None)?
    .children()
    .boolean_node("use_messenger_routing")?
    .resolves_at_compile_time(true)
    .default_null()?
    .info("Whether scheduled messages are routed to the Messenger senders configured for their class, as any other dispatched message is. A class with no sender configured still runs in the scheduler worker, and a \"transports\" option set on a task still wins.")
    .end()
    .array_node("schedules", None)?
    .info("Options of the schedules, keyed by schedule name, whether their tasks are declared with attributes or returned by a schedule provider.")
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .children()
    .boolean_node("stateful")?
    .resolves_at_compile_time(true)
    .info("Whether the schedule keeps its state in the \"cache.scheduler\" pool and, when locks are enabled, runs in only one worker at a time.")
    .default_false()?
    .end()
    .scalar_node("cache_pool")?
    .resolves_at_compile_time(true)
    .info("The cache pool that stores the state of the schedule, so that a restarted worker resumes where the previous one stopped.")
    .default_null()?
    .end()
    .scalar_node("lock_factory")?
    .resolves_at_compile_time(true)
    .info("The service ID of the lock factory used to run the schedule in only one worker at a time.")
    .default_null()?
    .end()
    .boolean_node("process_only_last_missed_run")?
    .resolves_at_compile_time(true)
    .info("Whether a task that missed several runs runs only once instead of once per missed run.")
    .default_false()?
    .end()
    .end()
    .end()
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for SchedulerBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        // the leading dot marks it as internal: it is consumed at build time
        // only and dropped from the compiled container by
        // RemoveBuildParametersPass; a "null" value is kept as-is so
        // SchedulerTransport can warn lazily, only when a scheduled message is
        // actually redispatched, instead of on every container build
        // regardless of whether the scheduler is actually used
        {
            let mut container = lock(container);
            for (parameter, option) in [
                (".scheduler.use_messenger_routing", "use_messenger_routing"),
                (".scheduler.schedules", "schedules"),
            ] {
                container.set_parameter(parameter, config::get(config, option).clone())?;
            }
        }

        import(configurator, "Resources/config/scheduler.php")?;

        let mut container = lock(container);
        let classes = Classes(container.class_registry());
        if !classes.class_exists(COMMAND) {
            container.remove_definition("console.command.scheduler_debug");
        }
        if !classes.interface_exists(DENORMALIZER_INTERFACE) {
            container.remove_definition("serializer.normalizer.scheduler_trigger");
        }

        autoconfigure_attributes(&mut container);
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for SchedulerBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        // before MessengerPass, which collects the "messenger.receiver" and
        // "messenger.message_handler" tags
        container.add_compiler_pass(
            Pass::new(AddScheduleMessengerPass::new()),
            PassType::BeforeOptimization,
            8,
        )?;
        Ok(())
    }
}

/// The tags of `#[AsSchedule]`, `#[AsPeriodicTask]` and `#[AsCronTask]`.
fn autoconfigure_attributes(container: &mut ContainerBuilder) {
    container.register_attribute_for_autoconfiguration(
        AsSchedule::CLASS,
        Arc::new(
            |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                let attribute = AsSchedule::new(&attribute.arguments).map_err(|e| thrown(&e))?;
                definition.add_tag(
                    "scheduler.schedule_provider",
                    php_array!["name" => attribute.name()],
                );
                Ok(())
            },
        ),
    );

    for (class, trigger) in [
        (AsPeriodicTask::CLASS, "every"),
        (AsCronTask::CLASS, "cron"),
    ] {
        container.register_attribute_for_autoconfiguration_with_reflector(
            class,
            Arc::new(
                move |definition: &Definition,
                      attribute: &AttributeMetadata,
                      reflector: &Reflector| {
                    // get_object_vars($attribute) + ['trigger' => ...]
                    let mut tag_attributes = if trigger == "every" {
                        AsPeriodicTask::new(&attribute.arguments).map(|task| task.properties())
                    } else {
                        AsCronTask::new(&attribute.arguments).map(|task| task.properties())
                    }
                    .map_err(|e| thrown(&e))?;
                    tag_attributes.insert("trigger", Value::from(trigger));
                    if let Reflector::Method {
                        class: declaring,
                        method,
                    } = reflector
                    {
                        if config::isset(&tag_attributes, "method") {
                            return Err(Error::logic(format!(
                                "\"{class}\" attribute cannot declare a method on \"{}::{}()\".",
                                declaring.name, method.name
                            )));
                        }
                        tag_attributes.insert("method", Value::from(method.name.as_str()));
                    }
                    definition.add_tag("scheduler.task", tag_attributes);
                    Ok(())
                },
            ),
            AttributeConfiguratorReflector::Typed(vec![
                "ReflectionClass".to_owned(),
                "ReflectionMethod".to_owned(),
            ]),
        );
    }
}

/// What the constructor of an attribute throws.
fn thrown(thrown: &Thrown) -> Error {
    Error::new(
        ErrorKind::Other(thrown.class.clone()),
        thrown.message.to_string_lossy(),
    )
}
