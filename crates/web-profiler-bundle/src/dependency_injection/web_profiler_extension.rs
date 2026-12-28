//! Port of Symfony\Bundle\WebProfilerBundle\DependencyInjection\WebProfilerExtension.php.
//!
//! Loads `profiler.php`, and `toolbar.php` when the toolbar or the
//! redirect interception is on.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle DependencyInjection/WebProfilerExtension.php

use std::sync::{Arc, MutexGuard};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::FileLocator;
use symfony_config::definition::ConfigurationInterface;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::loader::{
    PhpFileLoader, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Reference, Result};

use super::configuration::Configuration;
use crate::event_listener::web_debug_toolbar_listener::{DISABLED, ENABLED};
use crate::resources::config::{CONFIG_DIR, php_files};

/// `WebProfilerExtension::class`.
pub const CLASS: &str =
    "Symfony\\Bundle\\WebProfilerBundle\\DependencyInjection\\WebProfilerExtension";

/// `class WebProfilerExtension extends Extension`.
#[derive(Debug)]
pub struct WebProfilerExtension {
    base: Extension,
}

impl Default for WebProfilerExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl WebProfilerExtension {
    /// `new WebProfilerExtension()`.
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// The `Extension` base.
    pub const fn base(&self) -> &Extension {
        &self.base
    }

    /// `load()` on the shared container.
    fn load_shared(&self, configs: &[Value], shared: &SharedContainer) -> Result<()> {
        let configuration = self
            .base
            .get_configuration(&mut lock(shared), || Box::new(Configuration::new()))?
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    "Symfony\\Component\\DependencyInjection\\Extension\\Extension::processConfiguration(): Argument #1 ($configuration) must be of type Symfony\\Component\\Config\\Definition\\ConfigurationInterface, null given".to_owned(),
                )
            })?;
        let config = self.base.process_configuration(&*configuration, configs)?;

        // new PhpFileLoader($container, new FileLocator(__DIR__.'/../Resources/config'))
        let dir = format!("vendor://{CONFIG_DIR}");
        let loader = PhpFileLoader::new(
            shared.clone(),
            Arc::new(FileLocator::new([dir.as_bytes()])),
            None,
            false,
        );
        for (path, php) in php_files() {
            loader.register(&path, php);
        }
        let load = |file: &str| {
            loader
                .load(&Value::from(file), None)
                .map(|_| ())
                .map_err(|e| from_config_error(&e))
        };
        load("profiler.php")?;

        let toolbar = get(&config, "toolbar");
        let toolbar = toolbar.as_array().cloned().unwrap_or_default();
        let toolbar_enabled = get(&toolbar, "enabled").is_truthy();
        let intercept_redirects = get(&config, "intercept_redirects");
        if toolbar_enabled || intercept_redirects.is_truthy() {
            load("toolbar.php")?;
            let c = container(shared);
            let listener = c.get_definition("web_profiler.debug_toolbar")?;
            listener.replace_argument(4, get(&config, "excluded_ajax_paths"))?;
            listener.replace_argument(7, get(&toolbar, "ajax_replace"))?;
            drop(c);
            let mut c = container(shared);
            c.set_parameter(
                "web_profiler.debug_toolbar.intercept_redirects",
                intercept_redirects,
            )?;
            c.set_parameter(
                "web_profiler.debug_toolbar.mode",
                Value::Int(if toolbar_enabled { ENABLED } else { DISABLED }),
            )?;
        }

        container(shared)
            .get_definition("debug.file_link_formatter")?
            .replace_argument(
                3,
                ServiceClosureArgument::new(Value::from(Reference::new(
                    "debug.file_link_formatter.url_format",
                )))
                .to_value(),
            )?;
        Ok(())
    }
}

/// The container, locked: drop it before a `load()`.
fn container(shared: &SharedContainer) -> MutexGuard<'_, ContainerBuilder> {
    lock(shared)
}

/// `$array[$key]` (null when missing).
fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or_default()
}

impl ExtensionInterface for WebProfilerExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`: `web_profiler`, by the naming convention.
    fn get_alias(&self) -> String {
        "web_profiler".to_owned()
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
        Some(Configuration::CLASS.to_owned())
    }

    /// `getConfiguration($config, $container)`: the bundle's
    /// [`Configuration`].
    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(Configuration::new()))
    }
}
