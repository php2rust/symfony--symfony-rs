//! Port of Symfony\Component\DependencyInjection\Extension\ExtensionTrait.php:
//! runs an extension's `prependExtension()` or `loadExtension()` with a
//! `ContainerConfigurator` over the container, as a PHP configuration
//! file next to the extension's class would be run.
//!
//! The loaders are made as upstream makes them; the `PhpFileLoader` is
//! given the Rust ports of the PHP files the extension imports
//! ([`ConfigurableExtensionInterface::php_files`]). Upstream binds the
//! loader's private `$instanceof` by reference into the configurator;
//! here the configurator shares the loader, whose instanceof-conditionals
//! are emptied afterwards as upstream's `finally` does.
//!
//! [`ContainerTracker`] is the container as a
//! [`ContainerFileTracker`]: what `Configuration` and
//! `DefinitionFileLoader` are given as their `?ContainerBuilder`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Extension/ExtensionTrait.php

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Value;
use symfony_config::definition::loader::ContainerFileTracker;
use symfony_config::loader::{
    DelegatingLoader, LoaderInterface, LoaderResolver, LoaderResolverInterface,
};
use symfony_config::{Error as ConfigError, FileLocator};

use super::ConfigurableExtensionInterface;
use crate::container_builder::{ContainerBuilder, TrackContents};
use crate::exception::{Error, Result};
use crate::loader::configurator::ContainerConfigurator;
use crate::loader::{
    ClosureLoader, DirectoryLoader, GlobFileLoader, IniFileLoader, PhpFileLoader, SharedContainer,
    YamlFileLoader, cfg, lock,
};

/// The container as `Configuration`'s and `DefinitionFileLoader`'s
/// `?ContainerBuilder`: `fileExists($path)` tracks the file.
#[derive(Clone)]
pub struct ContainerTracker(pub SharedContainer);

impl ContainerFileTracker for ContainerTracker {
    fn file_exists(&self, path: &[u8]) -> std::result::Result<bool, ConfigError> {
        lock(&self.0)
            .file_exists(&String::from_utf8_lossy(path), &TrackContents::Yes)
            .map_err(cfg)
    }

    fn classes(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        Some(lock(&self.0).class_registry())
    }
}

/// `executeConfiguratorCallback($container, $callback, $subject,
/// $prepend)`: `callback` is called with a `ContainerConfigurator` whose
/// path and file are the subject's class file.
pub fn execute_configurator_callback(
    container: &SharedContainer,
    callback: impl FnOnce(&ContainerConfigurator) -> Result<()>,
    subject: &dyn ConfigurableExtensionInterface,
    prepend: bool,
) -> Result<()> {
    let env = {
        let container = lock(container);
        if container.has_parameter("kernel.environment") {
            match container.get_parameter("kernel.environment")? {
                Value::Null => None,
                value => Some(
                    value
                        .to_php_string()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
                ),
            }
        } else {
            None
        }
    };
    let (loader, php) = create_container_loader(container, env.as_deref(), prepend, subject);
    let file = String::from_utf8_lossy(&subject.file_name()).into_owned();
    let bundle_loader = loader
        .get_resolver()
        .map_err(crate::loader::di)?
        .resolve(&Value::string(file.as_str()), None);
    // $bundleLoader instanceof PhpFileLoader
    let is_php_loader = bundle_loader
        .is_some_and(|resolved| std::ptr::addr_eq(Arc::as_ptr(&resolved), Arc::as_ptr(&php)));
    if !is_php_loader {
        return Err(Error::logic("Unable to create the ContainerConfigurator."));
    }

    php.file_loader()
        .set_current_dir(&php2rs_compatibility_tools::value::path::dirname_str(&file));

    let configurator =
        ContainerConfigurator::new(container.clone(), php.clone(), &file, &file, env.as_deref());
    let result = callback(&configurator);
    // finally
    php.file_loader().state().instanceof = php2rs_compatibility_tools::value::PhpArray::new();
    php.file_loader()
        .register_aliases_for_singly_implemented_interfaces()?;
    result
}

/// `createContainerLoader($container, $env, $prepend)`: a
/// `DelegatingLoader` over the YAML, INI, PHP, glob, directory and closure
/// loaders, and the `PhpFileLoader` among them.
fn create_container_loader(
    container: &SharedContainer,
    env: Option<&str>,
    prepend: bool,
    subject: &dyn ConfigurableExtensionInterface,
) -> (Arc<DelegatingLoader>, Arc<PhpFileLoader>) {
    let locator = Arc::new(FileLocator::default());
    let php = PhpFileLoader::new(container.clone(), locator.clone(), env, prepend);
    for (path, file) in subject.php_files() {
        php.register(&path, file);
    }
    let loaders: Vec<Arc<dyn LoaderInterface>> = vec![
        YamlFileLoader::new(container.clone(), locator.clone(), env, prepend),
        IniFileLoader::new(container.clone(), locator.clone(), env, false),
        php.clone(),
        GlobFileLoader::new(container.clone(), locator.clone(), env, false),
        DirectoryLoader::new(container.clone(), locator, env, false),
        ClosureLoader::new(container.clone(), env),
    ];
    let resolver: Arc<dyn LoaderResolverInterface> = LoaderResolver::new(loaders);

    (DelegatingLoader::new(resolver), php)
}

/// Runs `body` on the container as a [`SharedContainer`] (what the
/// loaders and configurators fill), then puts it back: what an
/// extension's `load()` does to give a `PhpFileLoader` the container it
/// was handed.
pub fn with_shared(
    container: &mut ContainerBuilder,
    body: impl FnOnce(&SharedContainer) -> Result<()>,
) -> Result<()> {
    let shared = Arc::new(Mutex::new(std::mem::take(container)));
    let result = body(&shared);
    *container = match Arc::try_unwrap(shared) {
        Ok(mutex) => mutex.into_inner().unwrap_or_else(PoisonError::into_inner),
        Err(shared) => {
            let mut guard = shared.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *guard)
        }
    };
    result
}
