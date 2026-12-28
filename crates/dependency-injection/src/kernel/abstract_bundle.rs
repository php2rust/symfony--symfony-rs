//! Port of Symfony\Component\DependencyInjection\Kernel\AbstractBundle.php:
//! a bundle that is its own configurable extension.
//!
//! A PHP subclass overrides `configure()`, `prependExtension()`,
//! `loadExtension()`, `build()`, `boot()` or `shutdown()`, and may set
//! `$name`, `$path`, `$extensionAlias` or `$extension` in its
//! constructor. Here the subclass is a type that implements
//! [`AbstractBundleSubclass`] (and so `ConfigurableExtensionInterface`,
//! with the path of its class file), wrapped in an [`AbstractBundle`]
//! with its class name; the properties it sets are the `with_*()`
//! builders.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Kernel/AbstractBundle.php

use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::container::Container;
use crate::container_builder::ContainerBuilder;
use crate::container_interface::ContainerInterface;
use crate::exception::Result;
use crate::extension::{ConfigurableExtensionInterface, ExtensionInterface};
use crate::kernel::{BundleExtension, BundleInterface};

/// The methods an `AbstractBundle` subclass may override beyond
/// `ConfigurableExtensionInterface`'s; each does nothing by default, as
/// `AbstractBundle`'s. `boot()` and `shutdown()` are given the bundle's
/// `$this->container`.
pub trait AbstractBundleSubclass: ConfigurableExtensionInterface + 'static {
    /// `build($container)`.
    fn build(&self, _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    /// `boot()`.
    fn boot(&self, _container: Option<&Arc<dyn ContainerInterface>>) -> Result<()> {
        Ok(())
    }

    /// `shutdown()`.
    fn shutdown(&self, _container: Option<&Arc<dyn ContainerInterface>>) -> Result<()> {
        Ok(())
    }

    /// `$this` as a compiler pass, for a subclass that implements
    /// `CompilerPassInterface`.
    fn compiler_pass(&self) -> Option<crate::compiler::Pass> {
        None
    }
}

/// `abstract class AbstractBundle`, over the subclass `B`.
pub struct AbstractBundle<B> {
    class: String,
    name: OnceLock<String>,
    path: OnceLock<String>,
    extension_alias: Mutex<String>,
    extension: OnceLock<Arc<dyn ExtensionInterface>>,
    container: Mutex<Option<Arc<dyn ContainerInterface>>>,
    subject: Arc<B>,
}

impl<B> fmt::Debug for AbstractBundle<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AbstractBundle")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl<B: AbstractBundleSubclass> AbstractBundle<B> {
    /// The bundle of class `class` (`static::class`), its methods
    /// `subject`'s.
    pub fn new(class: impl Into<String>, subject: B) -> Self {
        Self {
            class: class.into(),
            name: OnceLock::new(),
            path: OnceLock::new(),
            extension_alias: Mutex::new(String::new()),
            extension: OnceLock::new(),
            container: Mutex::new(None),
            subject: Arc::new(subject),
        }
    }

    /// A subclass that sets `$this->name`.
    #[must_use]
    pub fn with_name(self, name: impl Into<String>) -> Self {
        let _ = self.name.set(name.into());
        self
    }

    /// A subclass that sets `$this->path`.
    #[must_use]
    pub fn with_path(self, path: impl Into<String>) -> Self {
        let _ = self.path.set(path.into());
        self
    }

    /// A subclass that sets `$this->extensionAlias`.
    #[must_use]
    pub fn with_extension_alias(self, alias: impl Into<String>) -> Self {
        *self
            .extension_alias
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = alias.into();
        self
    }

    /// A subclass that sets `$this->extension` to an extension object.
    /// (`false`, upstream's other value, makes `getContainerExtension()`
    /// a `\TypeError` in PHP, so it is not offered.)
    #[must_use]
    pub fn with_extension(self, extension: Arc<dyn ExtensionInterface>) -> Self {
        let _ = self.extension.set(extension);
        self
    }

    /// The subclass.
    pub fn subject(&self) -> &B {
        &self.subject
    }

    /// `$this->container`.
    pub fn container(&self) -> Option<Arc<dyn ContainerInterface>> {
        self.container
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl<B: AbstractBundleSubclass> BundleInterface for AbstractBundle<B> {
    fn class(&self) -> &str {
        &self.class
    }

    fn boot(&self) -> Result<()> {
        self.subject.boot(self.container().as_ref())
    }

    fn shutdown(&self) -> Result<()> {
        self.subject.shutdown(self.container().as_ref())
    }

    fn compiler_pass(&self) -> Option<crate::compiler::Pass> {
        self.subject.compiler_pass()
    }

    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        self.subject.build(container)
    }

    /// `getContainerExtension()`: a `BundleExtension` of the bundle,
    /// made once, under `$extensionAlias` (by default the name without
    /// its "Bundle" suffix, underscored).
    fn get_container_extension(&self) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        let alias = {
            let mut alias = self
                .extension_alias
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if alias.is_empty() {
                let name = self.get_name();
                // preg_replace('/Bundle$/', '', $name)
                let name = name.strip_suffix("Bundle").unwrap_or(&name);
                *alias = Container::underscore(name);
            }
            alias.clone()
        };

        let extension = self.extension.get_or_init(|| {
            let subject: Arc<dyn ConfigurableExtensionInterface> = self.subject.clone();
            Arc::new(BundleExtension::new(subject, &alias))
        });
        Ok(Some(extension.clone()))
    }

    /// `final getName()`: `$name`, by default the class's short name.
    fn get_name(&self) -> String {
        self.name
            .get_or_init(|| {
                self.class
                    .rfind('\\')
                    .map_or_else(|| self.class.clone(), |i| self.class[i + 1..].to_owned())
            })
            .clone()
    }

    /// `getPath()`: `$path`, by default two levels above the class file
    /// (the modern directory structure).
    fn get_path(&self) -> String {
        self.path
            .get_or_init(|| {
                let file = String::from_utf8_lossy(&self.subject.file_name()).into_owned();
                php2rs_compatibility_tools::value::path::dirname_str(
                    &php2rs_compatibility_tools::value::path::dirname_str(&file),
                )
            })
            .clone()
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn set_container(&self, container: Option<Arc<dyn ContainerInterface>>) {
        *self
            .container
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = container;
    }
}
