//! Port of Symfony\Component\HttpKernel\Bundle\AbstractBundle.php: a
//! `Bundle` whose container extension and path are the `DependencyInjection`
//! component's `AbstractBundle`'s (the bundle is its own configurable
//! extension, two directories above its class file).
//!
//! The subclass is a type implementing the `DependencyInjection`
//! component's [`AbstractBundleSubclass`]; this wraps that component's
//! [`BaseAbstractBundle`] and adds `getNamespace()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Bundle/AbstractBundle.php

use std::fmt;
use std::sync::{Arc, OnceLock};

use symfony_console::application::Application;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle as BaseAbstractBundle, AbstractBundleSubclass,
    BundleInterface as BaseBundleInterface,
};

use super::bundle::register_commands_deprecation;
use super::bundle_interface::{BUNDLE_PARENTS, BundleInterface, is_one_of, namespace_of};

/// `abstract class AbstractBundle extends Bundle`, over the subclass `B`.
pub struct AbstractBundle<B> {
    base: BaseAbstractBundle<B>,
    namespace: OnceLock<String>,
}

impl<B> fmt::Debug for AbstractBundle<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AbstractBundle").finish_non_exhaustive()
    }
}

impl<B: AbstractBundleSubclass> AbstractBundle<B> {
    /// `new $class()`, a subclass of `AbstractBundle`.
    pub fn new(class: impl Into<String>, subject: B) -> Self {
        Self {
            base: BaseAbstractBundle::new(class, subject),
            namespace: OnceLock::new(),
        }
    }

    /// `$this->name = $name` in the constructor.
    #[must_use]
    pub fn with_name(self, name: impl Into<String>) -> Self {
        self.map(|base| base.with_name(name))
    }

    /// `$this->path = $path` in the constructor.
    #[must_use]
    pub fn with_path(self, path: impl Into<String>) -> Self {
        self.map(|base| base.with_path(path))
    }

    /// `$this->extensionAlias = $alias` in the constructor.
    #[must_use]
    pub fn with_extension_alias(self, alias: impl Into<String>) -> Self {
        self.map(|base| base.with_extension_alias(alias))
    }

    /// `$this->extension = $extension` in the constructor.
    #[must_use]
    pub fn with_extension(self, extension: Arc<dyn ExtensionInterface>) -> Self {
        self.map(|base| base.with_extension(extension))
    }

    fn map(self, f: impl FnOnce(BaseAbstractBundle<B>) -> BaseAbstractBundle<B>) -> Self {
        Self {
            base: f(self.base),
            namespace: self.namespace,
        }
    }

    /// The `DependencyInjection` component's bundle this extends.
    pub fn base(&self) -> &BaseAbstractBundle<B> {
        &self.base
    }

    /// The subclass.
    pub fn subject(&self) -> &B {
        self.base.subject()
    }

    /// `$this->container`.
    pub fn container(&self) -> Option<Arc<dyn ContainerInterface>> {
        self.base.container()
    }

    /// `registerCommands($application)`: deprecated, does nothing else.
    #[deprecated(
        since = "8.1.0",
        note = "use the #[AsCommand] attribute or the \"console.command\" service tag instead of overriding this method"
    )]
    #[expect(clippy::unused_self, reason = "upstream's instance method")]
    pub fn register_commands(&self, _application: &Application) {
        register_commands_deprecation();
    }
}

impl<B: AbstractBundleSubclass> BaseBundleInterface for AbstractBundle<B> {
    fn class(&self) -> &str {
        self.base.class()
    }

    fn boot(&self) -> Result<()> {
        self.base.boot()
    }

    fn shutdown(&self) -> Result<()> {
        self.base.shutdown()
    }

    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        self.base.build(container)
    }

    /// `BaseAbstractBundle::getContainerExtension()`.
    fn get_container_extension(&self) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        self.base.get_container_extension()
    }

    fn get_name(&self) -> String {
        self.base.get_name()
    }

    /// `BaseAbstractBundle::getPath()`.
    fn get_path(&self) -> String {
        self.base.get_path()
    }

    fn set_container(&self, container: Option<Arc<dyn ContainerInterface>>) {
        self.base.set_container(container);
    }

    fn compiler_pass(&self) -> Option<symfony_dependency_injection::compiler::Pass> {
        self.base.compiler_pass()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &BUNDLE_PARENTS)
            || is_one_of(
                class,
                &["Symfony\\Component\\HttpKernel\\Bundle\\AbstractBundle"],
            )
    }
}

impl<B: AbstractBundleSubclass> BundleInterface for AbstractBundle<B> {
    fn get_namespace(&self) -> String {
        self.namespace
            .get_or_init(|| namespace_of(self.base.class()))
            .clone()
    }
}
