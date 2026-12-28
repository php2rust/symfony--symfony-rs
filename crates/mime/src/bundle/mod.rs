//! Port of `MimeBundle.php`: the `mime_types` service, and its guessers
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime MimeBundle.php

mod mime_type;

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, import};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, ContainerInterface, InvalidBehavior, Result};

use crate::dependency_injection::AddMimeTypeGuesserPass;

/// `MimeBundle::class`.
pub const MIME_BUNDLE: &str = "Symfony\\Component\\Mime\\MimeBundle";
const MIME_TYPE_GUESSER_INTERFACE: &str = "Symfony\\Component\\Mime\\MimeTypeGuesserInterface";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/mime",
    class_file: "MimeBundle.php",
    configs: &[("Resources/config/mime_type.php", mime_type::configure)],
};

/// `class MimeBundle extends AbstractBundle`: the subclass's methods;
/// [`MimeBundle::bundle`] is `new MimeBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MimeBundle;

impl MimeBundle {
    /// `new MimeBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(MIME_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for MimeBundle {
    fn configure(
        &self,
        _definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for MimeBundle {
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
        import(configurator, "Resources/config/mime_type.php")?;

        lock(container)
            .register_for_autoconfiguration(MIME_TYPE_GUESSER_INTERFACE)
            .add_tag("mime.mime_type_guesser", PhpArray::new());
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for MimeBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(AddMimeTypeGuesserPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }

    fn boot(&self, container: Option<&Arc<dyn ContainerInterface>>) -> Result<()> {
        // Instantiate the mime_types service so its setDefault() call fires.
        // The service is made public by AddMimeTypeGuesserPass only when custom guessers are tagged.
        if let Some(container) = container
            && container.has("mime_types")
        {
            container.get("mime_types", InvalidBehavior::Exception)?;
        }
        Ok(())
    }
}
