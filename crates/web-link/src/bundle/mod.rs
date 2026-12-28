//! Port of `WebLinkBundle.php`: the serializers, the parsers and the listener of the `Link` header
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link WebLinkBundle.php

pub mod services;
mod web_link;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::{BundleFiles, config, import};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer};

/// `WebLinkBundle::class`.
pub const WEB_LINK_BUNDLE: &str = "Symfony\\Component\\WebLink\\WebLinkBundle";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/web-link",
    class_file: "WebLinkBundle.php",
    configs: &[("Resources/config/web_link.php", web_link::configure)],
};

/// `class WebLinkBundle extends AbstractBundle`: the subclass's methods;
/// [`WebLinkBundle::bundle`] is `new WebLinkBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WebLinkBundle;

impl WebLinkBundle {
    /// `new WebLinkBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(WEB_LINK_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for WebLinkBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
            .root_node()
            .info("Web links configuration")
            .can_be_disabled(None)?;
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for WebLinkBundle {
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
        _container: &SharedContainer,
    ) -> Result<()> {
        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        import(configurator, "Resources/config/web_link.php")
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for WebLinkBundle {}
