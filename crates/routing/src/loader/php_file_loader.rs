//! Port of Symfony\Component\Routing\Loader\PhpFileLoader.php: loads a
//! PHP routing file.
//!
//! PHP `include`s the file. A Rust program has no PHP to run, so each
//! file is a Rust port of it ([`PhpFile`]), registered on the loader
//! under the file's path ([`PhpFileLoader::register`]); the file itself
//! must still exist, as the locator finds it and the collection tracks
//! it. What the file returns is handled as upstream handles it: a
//! configurator callable ([`RouteCallable`]) is called with a
//! `RoutingConfigurator`, an array is loaded as YAML files are, a
//! `RouteCollection` is the result. A port can also be registered for
//! every loader ([`register_port`]): the routing files of a bundle, which
//! the loaders a container makes are not given one by one. Loading a
//! path with no registered port is an error saying so.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/PhpFileLoader.php

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock, Weak};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::file_locator::FileLocatorInterface;
use symfony_config::loader::{FileLoader, LoaderInterface, LoaderResolverInterface};
use symfony_config::resource::FileResource;
use symfony_config::{Class as ConfigClass, Error as ConfigError, Located};

use super::configurator::{ErrorSlot, RoutingConfigurator};
use super::content_loader_trait::ContentLoader;
use super::invalid_argument;
use crate::route_collection::{RouteCollection, RouteCollectionObject};

/// `PhpFileLoader::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\PhpFileLoader";

/// What a PHP routing file sees: `$loader`, `$path` and `$file` (the
/// resource `load()` was given).
pub struct FileScope<'a> {
    pub loader: &'a Arc<PhpFileLoader>,
    pub path: &'a [u8],
    pub file: &'a Value,
    pub env: Option<&'a str>,
}

/// What `include` gives back.
pub enum Returned {
    /// No `return` (`1`), or `null`.
    Nothing,
    /// `return [...]`.
    Array(PhpArray),
    /// `return function (RoutingConfigurator $routes) { ... };`, or an
    /// invokable object.
    Callable(RouteCallable),
    /// Any other value: a `RouteCollection`, or what the loader refuses.
    Value(Value),
}

type CallableBody = dyn Fn(&RoutingConfigurator) -> Result<(), ConfigError> + Send + Sync;

/// A configurator callable: `function (RoutingConfigurator $routes)`.
#[derive(Clone)]
pub struct RouteCallable(Arc<CallableBody>);

impl RouteCallable {
    pub fn new(
        body: impl Fn(&RoutingConfigurator) -> Result<(), ConfigError> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(body))
    }
}

type FileBody = dyn Fn(&FileScope<'_>) -> Result<Returned, ConfigError> + Send + Sync;

/// The Rust port of one PHP routing file.
#[derive(Clone)]
pub struct PhpFile(Arc<FileBody>);

impl PhpFile {
    /// A file whose top-level code runs `body` and returns what it
    /// returns.
    pub fn new(
        body: impl Fn(&FileScope<'_>) -> Result<Returned, ConfigError> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(body))
    }

    /// `return function (RoutingConfigurator $routes) { ... };`.
    pub fn callable(
        body: impl Fn(&RoutingConfigurator) -> Result<(), ConfigError> + Send + Sync + 'static,
    ) -> Self {
        let callable = RouteCallable::new(body);
        Self::new(move |_| Ok(Returned::Callable(callable.clone())))
    }

    /// `return [...];`.
    pub fn array(body: impl Fn() -> PhpArray + Send + Sync + 'static) -> Self {
        Self::new(move |_| Ok(Returned::Array(body())))
    }
}

impl fmt::Debug for PhpFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PhpFile")
    }
}

/// The ports registered for every loader, by path.
static PORTS: RwLock<BTreeMap<Vec<u8>, PhpFile>> = RwLock::new(BTreeMap::new());

/// Registers the Rust port of the PHP file at `path` for every
/// `PhpFileLoader` (again: replaces it). A loader's own registrations
/// ([`PhpFileLoader::register`]) come first.
pub fn register_port(path: &str, file: PhpFile) {
    PORTS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(file_key(path.as_bytes()), file);
}

/// The port registered for every loader at `path`.
fn port(path: &[u8]) -> Option<PhpFile> {
    PORTS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&file_key(path))
        .cloned()
}

/// `PhpFileLoader`.
pub struct PhpFileLoader {
    file: FileLoader,
    files: RwLock<HashMap<Vec<u8>, PhpFile>>,
    this: Weak<Self>,
}

/// The key of a path in the registry: `\` and `/` alike, without `.` and
/// `..` (`import('../other.php')` names the file as PHP's `include` does).
fn file_key(path: &[u8]) -> Vec<u8> {
    let mut parts: Vec<&[u8]> = Vec::new();
    for part in path.split(|&c| c == b'\\' || c == b'/') {
        match part {
            b"." => {}
            b".."
                if parts
                    .last()
                    .is_some_and(|last| !matches!(*last, b"" | b"..")) =>
            {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join(&b'/')
}

/// `!$type`.
pub(crate) fn no_type(r#type: Option<&[u8]>) -> bool {
    matches!(r#type, None | Some(b"" | b"0"))
}

impl PhpFileLoader {
    /// `new PhpFileLoader($locator, $env)`.
    pub fn new(locator: Arc<dyn FileLocatorInterface>, env: Option<&str>) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let loader: Weak<dyn LoaderInterface> = this.clone();
            Self {
                file: FileLoader::new(locator, env.map(str::as_bytes), loader),
                files: RwLock::new(HashMap::new()),
                this: this.clone(),
            }
        })
    }

    /// Registers the Rust port of the PHP file at `path`.
    pub fn register(&self, path: &str, file: PhpFile) {
        self.files
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(file_key(path.as_bytes()), file);
    }

    /// The embedded `FileLoader`.
    pub fn file_loader(&self) -> &FileLoader {
        &self.file
    }

    /// `$this->env`.
    pub fn env(&self) -> Option<String> {
        self.file
            .loader()
            .env()
            .map(|e| String::from_utf8_lossy(e).into_owned())
    }

    fn this(&self) -> Result<Arc<Self>, ConfigError> {
        self.this.upgrade().ok_or_else(|| {
            ConfigError::new(ConfigClass::Error, "The PhpFileLoader is being dropped.")
        })
    }

    /// `load($file)`: the routes of the file.
    ///
    /// # Errors
    ///
    /// The file is not found, has no registered port, returns what the
    /// loader refuses, or its routes are invalid.
    pub fn load_collection(&self, file: &Value) -> Result<Arc<RouteCollectionObject>, ConfigError> {
        let name = super::string_of(
            file,
            "Symfony\\Component\\Config\\FileLocatorInterface::locate",
            1,
            "name",
        )?;
        let path = match self.file.get_locator().locate(&name, None, true)? {
            Located::Path(p) => p,
            Located::Paths(mut p) => p.remove(0),
        };
        self.file
            .set_current_dir(&php2rs_compatibility_tools::value::path::dirname(&path));

        let php = self
            .files
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&file_key(&path))
            .cloned()
            .or_else(|| port(&path))
            .ok_or_else(|| {
                ConfigError::new(
                    ConfigClass::Runtime,
                    format!(
                        "The PHP file \"{}\" has no Rust port registered on the PhpFileLoader (PhpFileLoader::register()); PHP code cannot run here.",
                        String::from_utf8_lossy(&path)
                    ),
                )
            })?;

        let file_resource = FileResource::new(&path)?;

        let this = self.this()?;
        let env = self.env();
        let result = (php.0)(&FileScope {
            loader: &this,
            path: &path,
            file,
            env: env.as_deref(),
        })?;

        let collection = match result {
            Returned::Callable(callback) => self.call_configurator(&callback, &path, &name)?,
            Returned::Array(result) => {
                let mut collection = RouteCollection::new();
                ContentLoader {
                    file_loader: &self.file,
                    class: CLASS,
                }
                .load_content(&mut collection, &result, &path, file)?;
                RouteCollectionObject::new(collection)
            }
            Returned::Nothing => return Err(not_a_collection(&path, &Value::Null)),
            Returned::Value(value) => {
                RouteCollectionObject::of(&value).ok_or_else(|| not_a_collection(&path, &value))?
            }
        };

        collection.lock().add_resource(Arc::new(file_resource));
        Ok(collection)
    }

    /// `callConfigurator($callback, $path, $file)`.
    fn call_configurator(
        &self,
        callback: &RouteCallable,
        path: &[u8],
        file: &[u8],
    ) -> Result<Arc<RouteCollectionObject>, ConfigError> {
        let collection = RouteCollectionObject::new(RouteCollection::new());
        let errors = ErrorSlot::default();
        {
            let configurator = RoutingConfigurator::new(
                Arc::clone(&collection),
                self.this()?,
                path,
                file,
                self.env().as_deref(),
                errors.clone(),
            );
            (callback.0)(&configurator)?;
        }
        if let Some(error) = errors.take() {
            return Err(error);
        }
        Ok(collection)
    }
}

fn not_a_collection(path: &[u8], result: &Value) -> ConfigError {
    invalid_argument(format!(
        "The return value in config file \"{}\" is expected to be a RouteCollection, an array or a configurator callable, but got \"{}\".",
        String::from_utf8_lossy(path),
        result.debug_type()
    ))
}

impl LoaderInterface for PhpFileLoader {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, resource: &Value, _type: Option<&[u8]>) -> Result<Value, ConfigError> {
        self.load_collection(resource).map(|c| c.to_value())
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        matches!(resource, Value::String(s) if php2rs_compatibility_tools::value::path::pathinfo_extension(s.as_bytes()) == b"php")
            && (no_type(r#type) || r#type == Some(b"php"))
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.file.loader().get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.file.loader().set_resolver(resolver);
    }

    fn as_file_loader(&self) -> Option<&FileLoader> {
        Some(&self.file)
    }
}
