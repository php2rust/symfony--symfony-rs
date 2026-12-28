//! Port of Symfony\Bundle\DebugBundle\DependencyInjection\DebugExtension.php.
//!
//! Loads `services.php` and sets the cloner's limits, the HTML dumper's
//! theme and where dumps go (`dump_destination`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/debug-bundle DependencyInjection/DebugExtension.php

use std::sync::{Arc, MutexGuard};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::FileLocator;
use symfony_config::definition::ConfigurationInterface;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::loader::{
    PhpFileLoader, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{
    ContainerBuilder, Error, ErrorKind, InvalidBehavior, Reference, Result,
};

use super::configuration::Configuration;
use crate::resources::config::{CONFIG_DIR, php_files};
use crate::services::{CONSOLE_COMMAND, SERVER_LOG_COMMAND};

/// `DebugExtension::class`.
pub const CLASS: &str = "Symfony\\Bundle\\DebugBundle\\DependencyInjection\\DebugExtension";

/// `ServerDumpPlaceholderCommand::class`.
pub const SERVER_DUMP_PLACEHOLDER_COMMAND: &str =
    crate::command::server_dump_placeholder_command::CLASS;

/// `ReflectionCaster::class`.
const REFLECTION_CASTER: &str = "Symfony\\Component\\VarDumper\\Caster\\ReflectionCaster";

/// `class DebugExtension extends Extension`.
#[derive(Debug)]
pub struct DebugExtension {
    base: Extension,
}

impl Default for DebugExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl DebugExtension {
    /// `new DebugExtension()`.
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
        {
            let mut c = container(shared);
            if !c.has_parameter("env(VAR_DUMPER_SERVER)") {
                c.set_parameter("env(VAR_DUMPER_SERVER)", "127.0.0.1:9912")?;
            }
        }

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
        loader
            .load(&Value::from("services.php"), None)
            .map_err(|e| from_config_error(&e))?;

        let mut c = container(shared);
        c.get_definition("var_dumper.cloner")?
            .add_method_call("setMaxItems", php_array![get(&config, "max_items")], false)?
            .add_method_call("setMinDepth", php_array![get(&config, "min_depth")], false)?
            .add_method_call(
                "setMaxString",
                php_array![get(&config, "max_string_length")],
                false,
            )?
            .add_method_call(
                "addCasters",
                // ReflectionCaster::UNSET_CLOSURE_FILE_INFO
                php_array![php_array![
                    "Closure" => format!("{REFLECTION_CASTER}::unsetClosureFileInfo"),
                ]],
                false,
            )?;

        let theme = get(&config, "theme");
        if !matches!(&theme, Value::String(s) if s.as_bytes() == b"dark") {
            c.get_definition("var_dumper.html_dumper")?
                .add_method_call("setTheme", php_array![theme], false)?;
        }

        let destination = get(&config, "dump_destination");
        match &destination {
            Value::Null => {
                c.get_definition("var_dumper.command.server_dump")?
                    .set_class(Some(SERVER_DUMP_PLACEHOLDER_COMMAND));
            }
            Value::String(s) if s.as_bytes().starts_with(b"tcp://") => {
                c.get_definition("debug.dump_listener")?
                    .replace_argument(2, Reference::new("var_dumper.server_connection"))?;
                c.get_definition("data_collector.dump")?
                    .replace_argument(4, Reference::new("var_dumper.server_connection"))?;
                c.get_definition("var_dumper.dump_server")?
                    .replace_argument(0, destination.clone())?;
                c.get_definition("var_dumper.server_connection")?
                    .replace_argument(0, destination.clone())?;
            }
            _ => {
                c.get_definition("var_dumper.cli_dumper")?
                    .replace_argument(0, destination.clone())?;
                c.get_definition("data_collector.dump")?
                    .replace_argument(4, Reference::new("var_dumper.cli_dumper"))?;
                c.get_definition("var_dumper.command.server_dump")?
                    .set_class(Some(SERVER_DUMP_PLACEHOLDER_COMMAND));
            }
        }

        c.get_definition("var_dumper.cli_dumper")?.add_method_call(
            "setDisplayOptions",
            php_array![php_array![
                "fileLinkFormat" => Reference::with_behavior(
                    "debug.file_link_formatter",
                    InvalidBehavior::Ignore,
                ),
            ]],
            false,
        )?;

        let registry = c.class_registry();
        let class_exists = |class: &str| registry.class(class).is_some();
        if !class_exists(CONSOLE_COMMAND) || !class_exists(SERVER_LOG_COMMAND) {
            c.remove_definition("monolog.command.server_log");
        }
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

impl ExtensionInterface for DebugExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`: `debug`, by the naming convention.
    fn get_alias(&self) -> String {
        "debug".to_owned()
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
