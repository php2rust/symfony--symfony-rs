//! The functional test bundles of the test case `ConfigDump`:
//! `DefaultConfigTestBundle` (its extension has a configuration with
//! defaults and loads nothing of it that the tests read),
//! `ExtensionWithoutConfigTestBundle` (an extension without
//! configuration) and `ServicesInBuildTestBundle` (registers a service in
//! `build()`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/DefaultConfigTestBundle/DefaultConfigTestBundle.php Tests/Functional/Bundle/DefaultConfigTestBundle/DependencyInjection/Configuration.php Tests/Functional/Bundle/DefaultConfigTestBundle/DependencyInjection/DefaultConfigTestExtension.php Tests/Functional/Bundle/ExtensionWithoutConfigTestBundle/ExtensionWithoutConfigTestBundle.php Tests/Functional/Bundle/ExtensionWithoutConfigTestBundle/DependencyInjection/ExtensionWithoutConfigTestExtension.php Tests/Functional/Bundle/ServicesInBuildTestBundle/ServicesInBuildTestBundle.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::definition::ConfigurationInterface;
use symfony_config::definition::builder::TreeBuilder;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

/// The namespace of the functional test bundles.
const BUNDLES: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\";

/// Upstream's `Tests/Functional/Bundle`, where the bundles' files are.
const BUNDLE_DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/framework-bundle/Tests/Functional/Bundle"
);

/// `DefaultConfigTestBundle\DependencyInjection\Configuration`.
struct DefaultConfigConfiguration;

impl ConfigurationInterface for DefaultConfigConfiguration {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("default_config_test")?;

        tree_builder
            .get_root_node()
            .children()
            .scalar_node("foo")?
            .default_value(Value::from("%default_config_test_foo%"))?
            .end()
            .scalar_node("baz")?
            .default_value(Value::from("%env(BAZ)%"))?
            .end()
            .end();

        Ok(tree_builder)
    }
}

/// `class DefaultConfigTestExtension extends Extension`.
struct DefaultConfigTestExtension {
    base: Extension,
}

impl ExtensionInterface for DefaultConfigTestExtension {
    fn class(&self) -> &str {
        self.base.class()
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        let config = self
            .base
            .process_configuration(&DefaultConfigConfiguration, configs)?;

        let value = |key: &str| config.get(&key.into()).cloned().unwrap_or_default();
        container.set_parameter("default_config_test", value("foo"))?;
        container.set_parameter("default_config_test", value("baz"))?;
        Ok(())
    }

    fn get_alias(&self) -> String {
        self.base.get_alias().unwrap_or_default()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }

    fn get_configuration_class(
        &self,
        _config: &[Value],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(format!(
            "{BUNDLES}DefaultConfigTestBundle\\DependencyInjection\\Configuration"
        ))
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(DefaultConfigConfiguration))
    }
}

/// `class ExtensionWithoutConfigTestExtension implements
/// ExtensionInterface`.
struct ExtensionWithoutConfigTestExtension;

impl ExtensionInterface for ExtensionWithoutConfigTestExtension {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\ExtensionWithoutConfigTestBundle\\DependencyInjection\\ExtensionWithoutConfigTestExtension"
    }

    fn load(&self, _configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        "extension_without_config_test".to_owned()
    }
}

/// Which of the bundles a [`ConfigBundle`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigBundle {
    DefaultConfig,
    ExtensionWithoutConfig,
    ServicesInBuild,
}

impl ConfigBundle {
    /// The bundle's short class name.
    fn name(self) -> &'static str {
        match self {
            Self::DefaultConfig => "DefaultConfigTestBundle",
            Self::ExtensionWithoutConfig => "ExtensionWithoutConfigTestBundle",
            Self::ServicesInBuild => "ServicesInBuildTestBundle",
        }
    }

    /// `new <Bundle>()`.
    pub fn bundle(self) -> Bundle<Self> {
        let name = self.name();
        Bundle::new(format!("{BUNDLES}{name}\\{name}"), self)
    }

    /// The bundle named `name` (`new <name>()` in a `bundles.php`).
    pub fn named(name: &str) -> Option<Self> {
        [
            Self::DefaultConfig,
            Self::ExtensionWithoutConfig,
            Self::ServicesInBuild,
        ]
        .into_iter()
        .find(|bundle| bundle.name() == name)
    }
}

impl BundleSubclass for ConfigBundle {
    fn file_name(&self) -> String {
        let name = self.name();
        format!("{BUNDLE_DIR}/{name}/{name}.php")
    }

    fn build(bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        if *bundle.subject() == Self::ServicesInBuild {
            container.register("services_in_build_test.service", Some("stdClass"))?;
        }
        Ok(())
    }

    fn create_container_extension(
        bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(match bundle.subject() {
            Self::DefaultConfig => Some(Arc::new(DefaultConfigTestExtension {
                base: Extension::new(format!(
                    "{BUNDLES}DefaultConfigTestBundle\\DependencyInjection\\DefaultConfigTestExtension"
                )),
            })),
            Self::ExtensionWithoutConfig => Some(Arc::new(ExtensionWithoutConfigTestExtension)),
            Self::ServicesInBuild => None,
        })
    }
}
