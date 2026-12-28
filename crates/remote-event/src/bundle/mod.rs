//! Port of `RemoteEventBundle.php`: the message handler that gives a remote event to its consumer
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/remote-event RemoteEventBundle.php

mod remote_event_config;
pub mod services;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{
    BundleFiles, attribute_argument, config, import,
};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, Reflector};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{Definition, Result};

use crate::attribute::AsRemoteEventConsumer;

/// `RemoteEventBundle::class`.
pub const REMOTE_EVENT_BUNDLE: &str = "Symfony\\Component\\RemoteEvent\\RemoteEventBundle";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/remote-event",
    class_file: "RemoteEventBundle.php",
    configs: &[(
        "Resources/config/remote_event.php",
        remote_event_config::configure,
    )],
};

/// `class RemoteEventBundle extends AbstractBundle`: the subclass's methods;
/// [`RemoteEventBundle::bundle`] is `new RemoteEventBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoteEventBundle;

impl RemoteEventBundle {
    /// `new RemoteEventBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(REMOTE_EVENT_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for RemoteEventBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition.root_node().can_be_disabled(None)?;
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for RemoteEventBundle {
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

        import(configurator, "Resources/config/remote_event.php")?;

        lock(container).register_attribute_for_autoconfiguration(
            AsRemoteEventConsumer::CLASS,
            Arc::new(
                |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                    let name = attribute_argument(&attribute.arguments, 0, "name")
                        .cloned()
                        .unwrap_or_default();
                    definition.add_tag("remote_event.consumer", php_array!["consumer" => name]);
                    Ok(())
                },
            ),
        );
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for RemoteEventBundle {}
