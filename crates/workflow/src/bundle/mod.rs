//! Port of Symfony\Component\Workflow\WorkflowBundle.php: the workflows of
//! the `workflow` configuration and of the `#[AsWorkflow]` classes, the
//! `workflow:dump` command and the profiler's collector.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow WorkflowBundle.php

mod configuration;
mod workflow_config;
mod workflow_debug_config;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_config::resource::ClassExistenceResource;
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, config, import};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, Reflector};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};
use symfony_event_dispatcher::dependency_injection::AddEventAliasesPass;

use crate::attribute::AsWorkflow;
use crate::dependency_injection::{
    WorkflowAttributePass, WorkflowDebugPass, WorkflowGuardListenerPass, WorkflowServiceRegistrar,
    WorkflowValidatorPass,
};
use crate::workflow_events::WorkflowEvents;

/// `WorkflowBundle::class`.
pub const WORKFLOW_BUNDLE: &str = "Symfony\\Component\\Workflow\\WorkflowBundle";
const CONSOLE_BUNDLE: &str = "Symfony\\Component\\Console\\ConsoleBundle";
const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/workflow",
    class_file: "WorkflowBundle.php",
    configs: &[
        ("Resources/config/workflow.php", workflow_config::configure),
        (
            "Resources/config/workflow_debug.php",
            workflow_debug_config::configure,
        ),
    ],
};

/// `class WorkflowBundle extends AbstractBundle`: the subclass's methods;
/// [`WorkflowBundle::bundle`] is `new WorkflowBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WorkflowBundle;

impl WorkflowBundle {
    /// `new WorkflowBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(WORKFLOW_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(CONSOLE_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for WorkflowBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        configuration::configure(definition)
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for WorkflowBundle {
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

        import(configurator, "Resources/config/workflow.php")?;

        {
            let mut container = lock(container);
            if !Classes(container.class_registry()).class_exists(COMMAND) {
                container.remove_definition("console.command.workflow_dump");
            }
        }

        import(configurator, "Resources/config/workflow_debug.php")?;

        let mut container = lock(container);
        let registrar = WorkflowServiceRegistrar::new();
        for (name, workflow) in config::array(config, "workflows").iter() {
            let workflow = workflow.as_array().cloned().unwrap_or_default();
            registrar.register(&mut container, &config::key(name), &workflow, None)?;
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for WorkflowBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        let classes = Classes(container.class_registry());
        let event_aliases = classes.class_exists(AddEventAliasesPass::CLASS);
        container.add_resource(Arc::new(ClassExistenceResource::new(
            AddEventAliasesPass::CLASS,
            Some(event_aliases),
        )));

        if event_aliases {
            let aliases = WorkflowEvents::ALIASES
                .iter()
                .map(|(class, event)| {
                    (
                        php2rs_compatibility_tools::value::Key::from(*class),
                        Value::from(*event),
                    )
                })
                .collect();
            container.add_compiler_pass(
                Pass::new(AddEventAliasesPass::new(
                    aliases,
                    PhpArray::new(),
                    PhpArray::new(),
                )),
                PassType::BeforeOptimization,
                0,
            )?;
        }

        container.register_attribute_for_autoconfiguration(
            AsWorkflow::CLASS,
            Arc::new(
                |definition: &Definition, _: &AttributeMetadata, _: &Reflector| {
                    definition.add_tag(".workflow.attribute", PhpArray::new());
                    Ok(())
                },
            ),
        );
        // Must be before the validator
        for (pass, priority) in [
            (Pass::new(WorkflowAttributePass::new()), 2),
            (Pass::new(WorkflowGuardListenerPass::new()), 0),
            (Pass::new(WorkflowValidatorPass::new()), 0),
        ] {
            container.add_compiler_pass(pass, PassType::BeforeOptimization, priority)?;
        }

        if container.get_parameter("kernel.debug")?.is_truthy() {
            container.add_compiler_pass(
                Pass::new(WorkflowDebugPass::new()),
                PassType::BeforeOptimization,
                0,
            )?;
        }
        Ok(())
    }
}
