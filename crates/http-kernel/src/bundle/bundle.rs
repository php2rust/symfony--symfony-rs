//! Port of Symfony\Component\HttpKernel\Bundle\Bundle.php: a bundle whose
//! container extension is the class `<Namespace>\DependencyInjection\<Name>Extension`.
//!
//! A PHP subclass may set `$name` or `$path` in its constructor and
//! override `build()`, `boot()`, `shutdown()`, `getContainerExtension()`,
//! `getContainerExtensionClass()`, `createContainerExtension()` or the
//! deprecated `registerCommands()`. Here
//! the subclass is a type that implements [`BundleSubclass`], wrapped in
//! a [`Bundle`] with its class name; the properties it sets are the
//! `with_*()` builders, and the methods it overrides are the trait's,
//! which get the [`Bundle`] (`$this`) and call its `parent_*()` methods
//! for `parent::`.
//!
//! `createContainerExtension()` is `class_exists($class) ? new $class() :
//! null`: PHP finds and builds the class by name. By default no class is
//! found here: a subclass that has an extension returns it from
//! [`BundleSubclass::create_container_extension`]. Its return type,
//! `?ExtensionInterface`, already rules out an object of another class,
//! so the "must implement" `LogicException` of `getContainerExtension()`
//! is unreachable in PHP (a `TypeError` is thrown first) and in Rust.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Bundle/Bundle.php

use std::any::Any;
use std::fmt;
use std::result::Result as StdResult;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::value::Thrown;
use symfony_console::application::Application;
use symfony_console::exception::{ConsoleError, Result as ConsoleResult};
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::BundleInterface as BaseBundleInterface;
use symfony_deprecation_contracts::trigger_deprecation;

use super::bundle_interface::{BUNDLE_PARENTS, BundleInterface, is_one_of, namespace_of};

/// What a subclass of `Bundle` overrides. Each method does what
/// `Bundle`'s does unless the subclass implements it.
pub trait BundleSubclass: Sized + Send + Sync + 'static {
    /// `(new \ReflectionClass($this))->getFileName()`: the file the
    /// subclass is declared in.
    fn file_name(&self) -> String;

    /// `build($container)`.
    fn build(_bundle: &Bundle<Self>, _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    /// `boot()`.
    fn boot(_bundle: &Bundle<Self>) -> Result<()> {
        Ok(())
    }

    /// `shutdown()`.
    fn shutdown(_bundle: &Bundle<Self>) -> Result<()> {
        Ok(())
    }

    /// `getContainerExtension()`.
    fn get_container_extension(
        bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        bundle.parent_get_container_extension()
    }

    /// `getContainerExtensionClass()`.
    fn get_container_extension_class(bundle: &Bundle<Self>) -> String {
        bundle.parent_get_container_extension_class()
    }

    /// `createContainerExtension()`: an instance of the class
    /// `getContainerExtensionClass()` names, when it exists. None does
    /// here unless the subclass returns it.
    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(None)
    }

    /// `registerCommands($application)` when the subclass overrides it
    /// (deprecated since 8.1); `None` (the default) when it does not.
    /// The framework bundle's console application calls an override and
    /// triggers the deprecation itself.
    fn register_commands(
        _bundle: &Bundle<Self>,
        _application: &mut Application,
    ) -> Option<ConsoleResult<()>> {
        None
    }

    /// The bundle as a compiler pass, for a subclass that implements
    /// `CompilerPassInterface`.
    fn compiler_pass(
        _bundle: &Bundle<Self>,
    ) -> Option<symfony_dependency_injection::compiler::Pass> {
        None
    }
}

/// `abstract class Bundle`, over the subclass `B`.
pub struct Bundle<B> {
    class: String,
    name: OnceLock<String>,
    namespace: OnceLock<String>,
    path: OnceLock<String>,
    /// `$extension`: unset (`None`), `false` (`Some(None)`) or the
    /// extension.
    #[expect(clippy::option_option, reason = "PHP's unset, false or extension")]
    extension: Mutex<Option<Option<Arc<dyn ExtensionInterface>>>>,
    container: Mutex<Option<Arc<dyn ContainerInterface>>>,
    subject: B,
}

impl<B> fmt::Debug for Bundle<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bundle")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl<B: BundleSubclass> Bundle<B> {
    /// `new $class()`, a subclass of `Bundle`.
    pub fn new(class: impl Into<String>, subject: B) -> Self {
        Self {
            class: class.into(),
            name: OnceLock::new(),
            namespace: OnceLock::new(),
            path: OnceLock::new(),
            extension: Mutex::new(None),
            container: Mutex::new(None),
            subject,
        }
    }

    /// `$this->name = $name` in the constructor.
    #[must_use]
    pub fn with_name(self, name: impl Into<String>) -> Self {
        let _ = self.name.set(name.into());
        self
    }

    /// `$this->path = $path` in the constructor.
    #[must_use]
    pub fn with_path(self, path: impl Into<String>) -> Self {
        let _ = self.path.set(path.into());
        self
    }

    /// `$this->extension = $extension` in the constructor (`null` leaves
    /// it unset, `false` is `Some(None)`).
    #[must_use]
    pub fn with_extension(self, extension: Option<Arc<dyn ExtensionInterface>>) -> Self {
        *self
            .extension
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(extension);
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

    /// `Bundle::getContainerExtension()`: the extension
    /// `createContainerExtension()` makes, once, when its alias is the
    /// bundle name without its "Bundle" suffix, underscored.
    ///
    /// # Errors
    ///
    /// The `LogicException` for an extension of another alias (not
    /// remembered: asked again, the extension is made again), or what
    /// `createContainerExtension()` throws.
    pub fn parent_get_container_extension(&self) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        let cached = self
            .extension
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(extension) = cached {
            return Ok(extension);
        }

        let extension = B::create_container_extension(self)?;
        if let Some(extension) = &extension {
            // check naming convention
            let name = self.get_name();
            let basename = name.strip_suffix("Bundle").unwrap_or(&name);
            let expected_alias = Container::underscore(basename);
            let alias = extension.get_alias();
            if !loose_equals(
                &Value::from(expected_alias.as_str()),
                &Value::from(alias.as_str()),
            ) {
                // A `\LogicException`, not the component's.
                return Err(Error::new(
                    ErrorKind::Other("LogicException".to_owned()),
                    format!(
                        "Users will expect the alias of the default extension of a bundle to be the underscored version of the bundle name (\"{expected_alias}\"). You can override \"Bundle::getContainerExtension()\" if you want to use \"{alias}\" or another alias."
                    ),
                ));
            }
        }
        let mut slot = self
            .extension
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Ok(slot.get_or_insert(extension).clone())
    }

    /// `Bundle::getContainerExtensionClass()`:
    /// `<Namespace>\DependencyInjection\<Name without "Bundle">Extension`.
    pub fn parent_get_container_extension_class(&self) -> String {
        let name = self.get_name();
        let basename = name.strip_suffix("Bundle").unwrap_or(&name);
        format!(
            "{}\\DependencyInjection\\{basename}Extension",
            self.get_namespace()
        )
    }

    /// `getContainerExtensionClass()`, as the subclass has it.
    pub fn get_container_extension_class(&self) -> String {
        B::get_container_extension_class(self)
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

/// What `Bundle::registerCommands()` triggers.
pub(crate) fn register_commands_deprecation() {
    trigger_deprecation(
        b"symfony/http-kernel",
        b"8.1",
        br#"The "Symfony\Component\HttpKernel\Bundle\Bundle::registerCommands()" method is deprecated, use the #[AsCommand] attribute or the "console.command" service tag instead of overriding this method"#,
    );
}

impl<B: BundleSubclass> BaseBundleInterface for Bundle<B> {
    fn class(&self) -> &str {
        &self.class
    }

    fn boot(&self) -> Result<()> {
        B::boot(self)
    }

    fn shutdown(&self) -> Result<()> {
        B::shutdown(self)
    }

    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        B::build(self, container)
    }

    fn get_container_extension(&self) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        B::get_container_extension(self)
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

    /// `getPath()`: `$path`, by default the directory of the class file.
    fn get_path(&self) -> String {
        self.path
            .get_or_init(|| {
                php2rs_compatibility_tools::value::path::dirname_str(&self.subject.file_name())
            })
            .clone()
    }

    fn set_container(&self, container: Option<Arc<dyn ContainerInterface>>) {
        *self
            .container
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = container;
    }

    fn compiler_pass(&self) -> Option<symfony_dependency_injection::compiler::Pass> {
        B::compiler_pass(self)
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &BUNDLE_PARENTS)
    }

    fn register_commands(&self, application: &mut dyn Any) -> Option<StdResult<(), Thrown>> {
        let application = application.downcast_mut::<Application>()?;
        B::register_commands(self, application)
            .map(|result| result.map_err(ConsoleError::into_thrown))
    }
}

impl<B: BundleSubclass> BundleInterface for Bundle<B> {
    fn get_namespace(&self) -> String {
        self.namespace
            .get_or_init(|| namespace_of(&self.class))
            .clone()
    }
}
