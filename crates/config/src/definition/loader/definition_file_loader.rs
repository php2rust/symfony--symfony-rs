//! Port of Symfony\Component\Config\Definition\Loader\DefinitionFileLoader.php:
//! loads a PHP file that defines a configuration tree.
//!
//! PHP `include`s the file. A Rust program has no PHP to run, so each
//! file is a Rust port of it ([`DefinitionFile`]), registered on the
//! loader under the file's path ([`DefinitionFileLoader::register`]); the
//! file itself must still exist, as the locator finds it. Loading a path
//! with no registered port is an error saying so.
//!
//! What the file returns is handled as upstream handles it: a callable
//! object ([`DefinitionCallable`]) is called with the arguments its
//! parameters' types ask for (a `DefinitionConfigurator`, the
//! `TreeBuilder`, the loader as `FileLoader` or `DefinitionFileLoader`);
//! anything else is ignored. A parameter without a single named type is
//! refused with upstream's `\InvalidArgumentException`; a type upstream's
//! `match` does not list throws PHP's `\UnhandledMatchError`.
//!
//! The optional `ContainerBuilder` is anything that tracks the files it
//! sees ([`ContainerFileTracker`]), so this crate does not depend on
//! `DependencyInjection`. Upstream's `final class
//! ProtectedDefinitionFileLoader extends DefinitionFileLoader` only hides
//! the loader's class from the included file; there is no included scope
//! here to hide it from.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Definition/Loader/DefinitionFileLoader.php

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock, Weak};

use php2rs_compatibility_tools::value::Value;

use crate::definition::builder::TreeBuilder;
use crate::definition::builder::tree_builder::CLASS as TREE_BUILDER;
use crate::definition::configurator::DefinitionConfigurator;
use crate::definition::configurator::definition_configurator::CLASS as DEFINITION_CONFIGURATOR;
use crate::file_locator::{FileLocatorInterface, Located};
use crate::loader::{FileLoader, LoaderInterface, LoaderResolverInterface};
use crate::{Class, Error, php};

pub const CLASS: &str = "Symfony\\Component\\Config\\Definition\\Loader\\DefinitionFileLoader";
const FILE_LOADER: &str = "Symfony\\Component\\Config\\Loader\\FileLoader";

/// The `?ContainerBuilder` upstream's loader is given: it tracks the
/// files the loader reads.
pub trait ContainerFileTracker: Send + Sync {
    /// `$container->fileExists($path)`.
    fn file_exists(&self, path: &[u8]) -> Result<bool, Error>;

    /// What a container knows of the application's classes, for the checks
    /// that a tree makes with PHP's `class_exists()`: the class registry of
    /// symfony/dependency-injection, which this crate cannot name.
    fn classes(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        None
    }
}

/// What a definition file sees: `$loader`, and its own path.
pub struct DefinitionFileScope<'a> {
    pub loader: &'a Arc<DefinitionFileLoader>,
    pub path: &'a [u8],
}

/// What `include` gives back.
pub enum Returned {
    /// No `return` (`1`), or `null`.
    Nothing,
    /// `return static function (TreeBuilder $treeBuilder) { ... };`, or
    /// an invokable object.
    Callable(DefinitionCallable),
    /// Anything else (an array, a callable string), which the loader
    /// ignores.
    Other(Value),
}

type FileBody = dyn Fn(&DefinitionFileScope<'_>) -> Result<Returned, Error> + Send + Sync;

/// The Rust port of one PHP definition file.
#[derive(Clone)]
pub struct DefinitionFile(Arc<FileBody>);

impl DefinitionFile {
    /// A file whose top-level code runs `body` and returns what it
    /// returns.
    pub fn new(
        body: impl Fn(&DefinitionFileScope<'_>) -> Result<Returned, Error> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(body))
    }

    /// `return function (...) { ... };`.
    pub fn callable(callable: DefinitionCallable) -> Self {
        Self::new(move |_| Ok(Returned::Callable(callable.clone())))
    }
}

impl fmt::Debug for DefinitionFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DefinitionFile")
    }
}

/// One argument `callConfigurator()` passes.
#[derive(Clone, Debug)]
pub enum Argument {
    /// `DefinitionConfigurator $definition`.
    Configurator(DefinitionConfigurator),
    /// `TreeBuilder $treeBuilder`.
    TreeBuilder(TreeBuilder),
    /// `FileLoader $loader` or `DefinitionFileLoader $loader`: the loader.
    Loader(Arc<DefinitionFileLoader>),
}

impl Argument {
    /// `get_debug_type($argument)`.
    pub const fn class(&self) -> &'static str {
        match self {
            Self::Configurator(_) => DEFINITION_CONFIGURATOR,
            Self::TreeBuilder(_) => TREE_BUILDER,
            Self::Loader(_) => CLASS,
        }
    }

    /// The `DefinitionConfigurator`, if this is one.
    pub const fn as_configurator(&self) -> Option<&DefinitionConfigurator> {
        match self {
            Self::Configurator(c) => Some(c),
            _ => None,
        }
    }

    /// The `TreeBuilder`, if this is one.
    pub const fn as_tree_builder(&self) -> Option<&TreeBuilder> {
        match self {
            Self::TreeBuilder(t) => Some(t),
            _ => None,
        }
    }

    /// The loader, if this is it.
    pub const fn as_loader(&self) -> Option<&Arc<DefinitionFileLoader>> {
        match self {
            Self::Loader(l) => Some(l),
            _ => None,
        }
    }
}

type CallableBody = dyn Fn(&[Argument]) -> Result<(), Error> + Send + Sync;

/// A callable a definition file returns: its parameters (each a type, if
/// it has exactly one named type, and a name) and its body, which is
/// given the arguments in the parameters' order.
#[derive(Clone)]
pub struct DefinitionCallable {
    parameters: Vec<(Option<String>, String)>,
    body: Arc<CallableBody>,
}

impl DefinitionCallable {
    /// `function (TreeBuilder $treeBuilder) { ... }` is
    /// `new(&[(Some(TreeBuilder::CLASS), "treeBuilder")], body)`; a
    /// parameter with no type, or a union of types, has `None`. A
    /// nullable type (`?TreeBuilder`) is its class.
    pub fn new(
        parameters: &[(Option<&str>, &str)],
        body: impl Fn(&[Argument]) -> Result<(), Error> + Send + Sync + 'static,
    ) -> Self {
        Self {
            parameters: parameters
                .iter()
                .map(|(r#type, name)| {
                    // ReflectionNamedType::getName() has no leading `\`.
                    let r#type = r#type.map(|t| t.strip_prefix('\\').unwrap_or(t).to_owned());
                    (r#type, (*name).to_owned())
                })
                .collect(),
            body: Arc::new(body),
        }
    }
}

impl fmt::Debug for DefinitionCallable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DefinitionCallable")
            .field("parameters", &self.parameters)
            .finish_non_exhaustive()
    }
}

/// `DefinitionFileLoader`.
pub struct DefinitionFileLoader {
    tree_builder: TreeBuilder,
    file: FileLoader,
    container: Option<Arc<dyn ContainerFileTracker>>,
    files: RwLock<HashMap<Vec<u8>, DefinitionFile>>,
    this: Weak<Self>,
}

impl fmt::Debug for DefinitionFileLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(CLASS)
    }
}

/// The key of a path in the registry: `\` and `/` alike.
fn file_key(path: &[u8]) -> Vec<u8> {
    path.iter()
        .map(|&b| if b == b'\\' { b'/' } else { b })
        .collect()
}

/// `pathinfo($path, PATHINFO_EXTENSION)`.
fn extension(path: &[u8]) -> &[u8] {
    let base = php2rs_compatibility_tools::value::path::basename(path);
    match base.iter().rposition(|&b| b == b'.') {
        Some(i) => &base[i + 1..],
        None => b"",
    }
}

/// PHP's `\UnhandledMatchError` for a string: the value in single quotes,
/// `\` escaped, cut to 15 bytes (PHP's
/// `zend.exception_string_param_max_len`) with "..." inside the quotes
/// after a cut.
fn unhandled_match_error(value: &str) -> Error {
    const MAX_LEN: usize = 15;
    let bytes = value.as_bytes();
    let shown = &bytes[..bytes.len().min(MAX_LEN)];
    let mut message = b"Unhandled match case '".to_vec();
    for &b in shown {
        if b == b'\\' {
            message.push(b'\\');
        }
        message.push(b);
    }
    if bytes.len() > MAX_LEN {
        message.extend_from_slice(b"...");
    }
    message.push(b'\'');
    Error::new(
        Class::Other {
            class: "UnhandledMatchError".to_owned(),
            exception: false,
        },
        message,
    )
}

impl DefinitionFileLoader {
    /// `new DefinitionFileLoader($treeBuilder, $locator, $container)`.
    pub fn new(
        tree_builder: TreeBuilder,
        locator: Arc<dyn FileLocatorInterface>,
        container: Option<Arc<dyn ContainerFileTracker>>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let loader: Weak<dyn LoaderInterface> = this.clone();
            Self {
                tree_builder,
                file: FileLoader::new(locator, None, loader),
                container,
                files: RwLock::new(HashMap::new()),
                this: this.clone(),
            }
        })
    }

    /// [`ContainerFileTracker::classes`] of the loader's container.
    pub fn classes(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        self.container.as_ref()?.classes()
    }

    /// Registers the Rust port of the PHP file at `path`.
    pub fn register(&self, path: impl AsRef<[u8]>, file: DefinitionFile) {
        self.files
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(file_key(path.as_ref()), file);
    }

    /// The embedded `FileLoader`.
    pub const fn file_loader(&self) -> &FileLoader {
        &self.file
    }

    /// `$loader->setCurrentDir($dir)`.
    pub fn set_current_dir(&self, dir: &[u8]) {
        self.file.set_current_dir(dir);
    }

    /// `$loader->import($resource, $type, $ignoreErrors, $sourceResource)`.
    pub fn import(
        &self,
        resource: &Value,
        r#type: Option<&[u8]>,
        ignore_errors: bool,
        source_resource: Option<&[u8]>,
    ) -> Result<Value, Error> {
        self.file.import(
            resource,
            r#type,
            ignore_errors,
            source_resource,
            &Value::Null,
        )
    }

    fn this(&self) -> Result<Arc<Self>, Error> {
        self.this
            .upgrade()
            .ok_or_else(|| Error::new(Class::Logic, "The DefinitionFileLoader is being dropped."))
    }

    /// `callConfigurator($callback, $configurator, $path)`: resolves the
    /// callable's parameters and calls it.
    fn call_configurator(
        &self,
        callback: &DefinitionCallable,
        configurator: &DefinitionConfigurator,
        path: &[u8],
    ) -> Result<(), Error> {
        let mut arguments = Vec::with_capacity(callback.parameters.len());
        for (r#type, name) in &callback.parameters {
            let Some(r#type) = r#type else {
                let mut message =
                    format!("Could not resolve argument \"${name}\" for \"").into_bytes();
                message.extend_from_slice(path);
                message.extend_from_slice(
                    format!(
                        "\". You must typehint it (for example with \"{DEFINITION_CONFIGURATOR}\")."
                    )
                    .as_bytes(),
                );
                return Err(Error::new(Class::InvalidArgument, message));
            };
            arguments.push(match r#type.as_str() {
                DEFINITION_CONFIGURATOR => Argument::Configurator(configurator.clone()),
                TREE_BUILDER => Argument::TreeBuilder(self.tree_builder.clone()),
                FILE_LOADER | CLASS => Argument::Loader(self.this()?),
                other => return Err(unhandled_match_error(other)),
            });
        }

        (callback.body)(&arguments)
    }
}

impl LoaderInterface for DefinitionFileLoader {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, resource: &Value, _type: Option<&[u8]>) -> Result<Value, Error> {
        let name = php::string_value(resource)?;
        let path = match self.file.get_locator().locate(&name, None, true)? {
            Located::Path(path) => path,
            Located::Paths(paths) => paths.into_iter().next().unwrap_or_default(),
        };
        self.file
            .set_current_dir(&php2rs_compatibility_tools::value::path::dirname(&path));
        if let Some(container) = &self.container {
            container.file_exists(&path)?;
        }

        let file = self
            .files
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&file_key(&path))
            .cloned()
            .ok_or_else(|| {
                let mut message = b"The PHP file \"".to_vec();
                message.extend_from_slice(&path);
                message.extend_from_slice(b"\" has no Rust port registered on the DefinitionFileLoader (DefinitionFileLoader::register()); PHP code cannot run here.");
                Error::new(Class::Runtime, message)
            })?;

        let this = self.this()?;
        let returned = (file.0)(&DefinitionFileScope {
            loader: &this,
            path: &path,
        })?;
        if let Returned::Callable(callback) = returned {
            let configurator =
                DefinitionConfigurator::new(self.tree_builder.clone(), this, &path, &name);
            self.call_configurator(&callback, &configurator, &path)?;
        }

        Ok(Value::Null)
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        let Value::String(resource) = resource else {
            return false;
        };

        if r#type.is_none() && extension(resource.as_bytes()) == b"php" {
            return true;
        }

        r#type == Some(b"php")
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, Error> {
        self.file.loader().get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.file.loader().set_resolver(resolver);
    }

    fn as_file_loader(&self) -> Option<&FileLoader> {
        Some(&self.file)
    }
}
