//! Port of Symfony\Component\DependencyInjection\Loader\PhpFileLoader.php:
//! loads a PHP service configuration file.
//!
//! PHP `include`s the file. A Rust program has no PHP to run, so each
//! file is a Rust port of it ([`PhpFile`]), registered on the loader
//! under the file's path ([`PhpFileLoader::register`]); the file itself
//! must still exist, as the locator finds it and the container tracks
//! it. What the file returns is handled as upstream handles it: a
//! callable ([`ConfigCallable`]) is called with the arguments its
//! parameters ask for (a `ContainerConfigurator`, the `ContainerBuilder`,
//! the loader, `string $env`), `#[When]` and `#[WhenNot]` included; an
//! array is loaded as YAML files are (`imports`, `parameters`,
//! `services`, extension configs, `when@env`). Loading a path with no
//! registered port is an error saying so.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/PhpFileLoader.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, RwLock, Weak};

use php_value::{Key, PhpArray, Value};
use symfony_config::file_locator::FileLocatorInterface;
use symfony_config::loader::{
    FileLoader as BaseFileLoader, LoaderInterface, LoaderResolverInterface,
};
use symfony_config::{Error as ConfigError, Located};

use super::configurator::{ContainerConfigurator, process_value};
use super::content_loader_trait::ContentLoader;
use super::ini_file_loader::extension;
use super::{FileLoader, SharedContainer, cfg, lock};
use crate::container_builder::TrackContents;
use crate::exception::{Error, ErrorKind, Result};

pub const CLASS: &str = "Symfony\\Component\\DependencyInjection\\Loader\\PhpFileLoader";
const CONTAINER_BUILDER: &str = "Symfony\\Component\\DependencyInjection\\ContainerBuilder";
const FILE_LOADER: &str = "Symfony\\Component\\DependencyInjection\\Loader\\FileLoader";

/// What a PHP configuration file sees: `$container`, `$loader`,
/// `$resource`, `$type`, `$path` and `$env`.
pub struct FileScope<'a> {
    pub container: &'a SharedContainer,
    pub loader: &'a Arc<PhpFileLoader>,
    pub resource: &'a Value,
    pub r#type: Option<&'a [u8]>,
    pub path: &'a str,
    pub env: Option<&'a str>,
}

/// What `include` gives back.
pub enum Returned {
    /// No `return` (`1`), or `null`.
    Nothing,
    /// `return [...]`.
    Array(PhpArray),
    /// `return function (ContainerConfigurator $container) { ... }`, or
    /// an invokable object.
    Callable(ConfigCallable),
    /// Anything else, which the loader ignores.
    Other(Value),
}

type FileBody = dyn Fn(&FileScope<'_>) -> Result<Returned> + Send + Sync;

/// The Rust port of one PHP configuration file.
#[derive(Clone)]
pub struct PhpFile(Arc<FileBody>);

impl PhpFile {
    /// A file whose top-level code runs `body` (with `$container` and
    /// `$loader`) and returns what it returns.
    pub fn new(body: impl Fn(&FileScope<'_>) -> Result<Returned> + Send + Sync + 'static) -> Self {
        Self(Arc::new(body))
    }

    /// `return function (...) { ... };`.
    pub fn callable(callable: ConfigCallable) -> Self {
        Self::new(move |_| Ok(Returned::Callable(callable.clone())))
    }

    /// `return [...];`, built when the file is loaded (`env()`,
    /// `service()` and the like are values).
    pub fn array(body: impl Fn() -> PhpArray + Send + Sync + 'static) -> Self {
        Self::new(move |_| Ok(Returned::Array(body())))
    }
}

impl fmt::Debug for PhpFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PhpFile")
    }
}

/// The arguments `callConfigurator()` resolved, by the parameters' types.
pub struct ConfigArguments {
    /// `ContainerConfigurator $container`.
    pub configurator: ContainerConfigurator,
    /// `ContainerBuilder $container`.
    pub container: SharedContainer,
    /// `PhpFileLoader $loader` (or `FileLoader`).
    pub loader: Arc<PhpFileLoader>,
    /// `string $env`.
    pub env: Option<String>,
}

type CallableBody = dyn Fn(&ConfigArguments) -> Result<()> + Send + Sync;

/// A configuration callable with what reflection tells upstream about it:
/// its parameters (type and name) and its `#[When]` and `#[WhenNot]`
/// attributes.
#[derive(Clone)]
pub struct ConfigCallable {
    parameters: Vec<(String, String)>,
    when: Vec<String>,
    when_not: Vec<String>,
    body: Arc<CallableBody>,
}

impl ConfigCallable {
    /// `function (ContainerConfigurator $container) { ... }`.
    pub fn new(body: impl Fn(&ConfigArguments) -> Result<()> + Send + Sync + 'static) -> Self {
        Self::with_parameters(&[(ContainerConfigurator::CLASS, "container")], body)
    }

    /// A callable whose parameters are `(type, name)` pairs: a class
    /// name, `"string"`, or `""` for an untyped parameter.
    pub fn with_parameters(
        parameters: &[(&str, &str)],
        body: impl Fn(&ConfigArguments) -> Result<()> + Send + Sync + 'static,
    ) -> Self {
        Self {
            parameters: parameters
                .iter()
                .map(|(t, n)| ((*t).to_string(), (*n).to_string()))
                .collect(),
            when: Vec::new(),
            when_not: Vec::new(),
            body: Arc::new(body),
        }
    }

    /// `#[When(env: $env)]`.
    #[must_use]
    pub fn when(mut self, env: &str) -> Self {
        self.when.push(env.to_string());
        self
    }

    /// `#[WhenNot(env: $env)]`.
    #[must_use]
    pub fn when_not(mut self, env: &str) -> Self {
        self.when_not.push(env.to_string());
        self
    }
}

/// `PhpFileLoader`.
pub struct PhpFileLoader {
    file: FileLoader,
    content: ContentLoader,
    files: RwLock<HashMap<String, PhpFile>>,
    destruct_errors: Mutex<Vec<Error>>,
    this: Weak<Self>,
}

/// The key of a path in the registry: `\` and `/` alike, and an
/// embedded (`vendor://`) path with its `..` segments resolved. Another
/// path has its `.` and `..` segments resolved by name (an import such
/// as `../php/simple.php` from `yaml/` names the file registered as
/// `php/simple.php`).
fn file_key(path: &str) -> String {
    let path = symfony_finder::embedded::resolve(&path.replace('\\', "/"));
    if path.contains("://") {
        return path;
    }
    let mut segments: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "." => {}
            ".." if segments.last().is_some_and(|s| !s.is_empty() && *s != "..") => {
                segments.pop();
            }
            _ => segments.push(segment),
        }
    }
    segments.join("/")
}

impl PhpFileLoader {
    /// `new PhpFileLoader($container, $locator, $env, $prepend)`.
    pub fn new(
        container: SharedContainer,
        locator: Arc<dyn FileLocatorInterface>,
        env: Option<&str>,
        prepend: bool,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let loader: Weak<dyn LoaderInterface> = this.clone();
            let file = FileLoader::new(container, locator, env, prepend, loader);
            // protected bool $autoRegisterAliasesForSinglyImplementedInterfaces = false;
            file.set_auto_register_aliases_for_singly_implemented_interfaces(false);
            Self {
                file,
                content: ContentLoader::new(CLASS),
                files: RwLock::new(HashMap::new()),
                destruct_errors: Mutex::new(Vec::new()),
                this: this.clone(),
            }
        })
    }

    /// Registers the Rust port of the PHP file at `path`.
    pub fn register(&self, path: &str, file: PhpFile) {
        self.files
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(file_key(path), file);
    }

    /// The embedded `FileLoader`.
    pub fn file_loader(&self) -> &FileLoader {
        &self.file
    }

    /// Keeps an error a configurator met when it was dropped (PHP's
    /// `__destruct()`), for the loader to return.
    pub(crate) fn keep_destruct_error(&self, error: Error) {
        self.destruct_errors
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(error);
    }

    /// The first error a configurator met when it was dropped, if any.
    pub fn take_destruct_error(&self) -> Option<Error> {
        let mut errors = self
            .destruct_errors
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if errors.is_empty() {
            None
        } else {
            let first = errors.remove(0);
            errors.clear();
            Some(first)
        }
    }

    fn this(&self) -> Result<Arc<Self>> {
        self.this
            .upgrade()
            .ok_or_else(|| Error::logic("The PhpFileLoader is being dropped."))
    }

    /// `callConfigurator($callback, $containerConfigurator, $path)`:
    /// resolves the callable's parameters and calls it.
    fn call_configurator(
        &self,
        callback: &ConfigCallable,
        configurator: ContainerConfigurator,
        path: &str,
    ) -> Result<()> {
        let env = self.file.env();

        if !callback.when.is_empty() && !callback.when_not.is_empty() {
            return Err(Error::logic(
                "Using both #[When] and #[WhenNot] attributes on the same target is not allowed.",
            ));
        }

        // Excluded when it has attributes, unless a #[When] names the
        // environment; then a #[WhenNot] decides.
        let mut excluded = (!callback.when.is_empty() || !callback.when_not.is_empty())
            && !callback
                .when
                .iter()
                .any(|e| env.as_deref() == Some(e.as_str()));
        for e in &callback.when_not {
            excluded = env.as_deref() == Some(e.as_str());
            if excluded {
                break;
            }
        }
        if excluded {
            return Ok(());
        }

        for (r#type, name) in &callback.parameters {
            if r#type.is_empty() {
                return Err(spl_invalid_argument(format!(
                    "Could not resolve argument \"${name}\" for \"{path}\". You must typehint it (for example with \"{}\" or \"{CONTAINER_BUILDER}\").",
                    ContainerConfigurator::CLASS
                )));
            }
            let resolved = match r#type.as_str() {
                ContainerConfigurator::CLASS | CONTAINER_BUILDER | FILE_LOADER | CLASS => true,
                "string" => env.is_some() && name == "env",
                _ => false,
            };
            if !resolved {
                return Err(spl_invalid_argument(format!(
                    "Could not resolve argument \"{type} ${name}\" for \"{path}\"."
                )));
            }
        }

        let arguments = ConfigArguments {
            container: self.file.container().clone(),
            loader: self.this()?,
            env,
            configurator,
        };

        self.file.state().importing += 1;
        let result = (callback.body)(&arguments);
        drop(arguments);
        // finally
        self.file.state().importing -= 1;
        result?;
        self.take_destruct_error().map_or(Ok(()), Err)
    }

    /// The array a file returned, loaded as upstream loads it.
    fn load_array(&self, result: &PhpArray, path: &str) -> Result<()> {
        self.load_sections(result, path)?;

        for (namespace, config) in result.iter() {
            let namespace = key_string(namespace);
            let Value::Array(config) = config else {
                return Err(Error::invalid_argument(format!(
                    "The \"{namespace}\" key should contain an array in \"{path}\"."
                )));
            };
            if ["imports", "parameters", "services"].contains(&namespace.as_str()) {
                continue;
            }
            if let Some(env) = namespace.strip_prefix("when@") {
                let mut container = lock(self.file.container());
                let mut known = Vec::new();
                if container.has_parameter(".container.known_envs")
                    && let Value::Array(envs) = container.get_parameter(".container.known_envs")?
                {
                    for (_, e) in envs.iter() {
                        if let Some(s) = e.to_php_string() {
                            let s = String::from_utf8_lossy(s.as_bytes()).into_owned();
                            if !known.contains(&s) {
                                known.push(s);
                            }
                        }
                    }
                }
                if !known.iter().any(|k| k == env) {
                    known.push(env.to_string());
                }
                container.set_parameter(
                    ".container.known_envs",
                    Value::Array(PhpArray::list(
                        known.iter().map(|k| Value::from(k.as_str())),
                    )),
                )?;
                continue;
            }
            self.file
                .load_extension_config(&namespace, processed(config, false)?)?;
        }

        // per-env configuration
        if let Some(env) = self.file.env().filter(|e| !e.is_empty() && e != "0") {
            let when = format!("when@{env}");
            if let Some(value) = result
                .get(&Key::from(when.as_str()))
                .filter(|v| !v.is_null())
            {
                let Value::Array(value) = value else {
                    return Err(Error::invalid_argument(format!(
                        "The \"{when}\" key should contain an array in \"{path}\"."
                    )));
                };

                self.load_sections(value, path)?;

                for (namespace, config) in value.iter() {
                    let namespace = key_string(namespace);
                    let Value::Array(config) = config else {
                        return Err(Error::invalid_argument(format!(
                            "The \"{namespace}\" key should contain an array in \"{path}\"."
                        )));
                    };
                    if !["imports", "parameters", "services"].contains(&namespace.as_str())
                        && !namespace.starts_with("when@")
                    {
                        self.file
                            .load_extension_config(&namespace, processed(config, false)?)?;
                    }
                }
            }
        }

        Ok(())
    }

    /// `loadContent(['imports' => ..., 'parameters' => ..., 'services'
    /// => ...], $path)` of an array.
    fn load_sections(&self, result: &PhpArray, path: &str) -> Result<()> {
        let section = |name: &str, allow_services: bool| -> Result<Value> {
            let value = result
                .get(&Key::from(name))
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or(Value::Array(PhpArray::new()));
            process_value(value, allow_services)
        };
        let mut content = PhpArray::new();
        content.insert("imports", section("imports", false)?);
        content.insert("parameters", section("parameters", false)?);
        content.insert("services", section("services", true)?);
        self.content
            .load_content(&self.file, &content, path)
            .map_err(super::di)
    }

    fn load_path(&self, resource: &Value, r#type: Option<&[u8]>, path: &str) -> Result<()> {
        let php = self
            .files
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&file_key(path))
            .cloned()
            .ok_or_else(|| {
                Error::runtime(format!(
                    "The PHP file \"{path}\" has no Rust port registered on the PhpFileLoader (PhpFileLoader::register()); PHP code cannot run here."
                ))
            })?;

        let this = self.this()?;
        let env = self.file.env();
        let returned = (php.0)(&FileScope {
            container: self.file.container(),
            loader: &this,
            resource,
            r#type,
            path,
            env: env.as_deref(),
        })?;

        match returned {
            Returned::Callable(callable) => {
                let resource = resource.to_php_string().map_or_else(String::new, |s| {
                    String::from_utf8_lossy(s.as_bytes()).into_owned()
                });
                let configurator = ContainerConfigurator::new(
                    self.file.container().clone(),
                    this,
                    path,
                    &resource,
                    env.as_deref(),
                );
                self.call_configurator(&callable, configurator, path)?;
            }
            Returned::Array(result) => {
                self.file.state().importing += 1;
                let loaded = self.load_array(&result, path);
                // finally
                self.file.state().importing -= 1;
                loaded?;
            }
            Returned::Nothing | Returned::Other(_) => {}
        }

        self.file.load_extension_configs().map_err(super::di)
    }
}

fn processed(config: &PhpArray, allow_services: bool) -> Result<PhpArray> {
    Ok(
        match process_value(Value::Array(config.clone()), allow_services)? {
            Value::Array(a) => a,
            _ => PhpArray::new(),
        },
    )
}

fn key_string(key: &Key) -> String {
    String::from_utf8_lossy(&symfony_config::php::key_bytes(key)).into_owned()
}

/// PHP's own `\InvalidArgumentException`.
fn spl_invalid_argument(message: String) -> Error {
    Error::new(ErrorKind::Other("InvalidArgumentException".into()), message)
}

impl LoaderInterface for PhpFileLoader {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(
        &self,
        resource: &Value,
        r#type: Option<&[u8]>,
    ) -> std::result::Result<Value, ConfigError> {
        let name = symfony_config::php::string_value(resource)?;
        let path = match self.file.base().get_locator().locate(&name, None, true)? {
            Located::Path(p) => p,
            Located::Paths(mut ps) => ps.remove(0),
        };
        let path = String::from_utf8_lossy(&path).into_owned();
        self.file
            .set_current_dir(&php_value::path::dirname_str(&path));
        lock(self.file.container())
            .file_exists(&path, &TrackContents::Yes)
            .map_err(cfg)?;

        let instanceof = std::mem::take(&mut self.file.state().instanceof);
        let result = self.load_path(resource, r#type, &path);
        // finally
        self.file.state().instanceof = instanceof;
        let aliases = self
            .file
            .register_aliases_for_singly_implemented_interfaces();
        result.map_err(cfg)?;
        aliases.map_err(cfg)?;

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

    fn get_resolver(&self) -> std::result::Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.file.base().loader().get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.file.base().loader().set_resolver(resolver);
    }

    fn as_file_loader(&self) -> Option<&BaseFileLoader> {
        Some(self.file.base())
    }
}
