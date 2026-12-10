//! `Twig\Loader\FilesystemLoader` as a container service, over the
//! templates the application compiled ahead of time.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its loaders (Rc); the service is shared (Arc)"
)]

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use twig::Source;
use twig::loader::{
    CompiledEntry, CompiledLoader, FilesystemLoader, Loader, MAIN_NAMESPACE, TemplateLoader,
};
use twig::template::CompiledTemplate;

/// `Twig\Loader\FilesystemLoader`.
pub const CLASS: &str = "Twig\\Loader\\FilesystemLoader";

/// What gives a set of compiled templates (a build script's generated
/// `TEMPLATES`): a function, because the templates are not `Sync`.
pub type Templates = fn() -> &'static [CompiledEntry];

/// The compiled templates, by the name they were registered under.
static TEMPLATES: Mutex<BTreeMap<&'static str, Templates>> = Mutex::new(BTreeMap::new());

/// Registers a set of compiled templates under `name` (again: replaces
/// it). The loaders of the container find a file's compiled template by
/// its source code, as [`CompiledLoader`] does; the string templates of
/// `createTemplate()` by their name.
pub fn register_templates(name: &'static str, templates: Templates) {
    TEMPLATES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name, templates);
}

/// All the registered templates.
fn templates() -> Vec<CompiledEntry> {
    TEMPLATES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .values()
        .flat_map(|templates| templates().iter().copied())
        .collect()
}

/// The paths of each namespace, in the order they were first given.
type Paths = Vec<(String, Vec<String>)>;

#[derive(Debug, Default)]
struct State {
    root: Option<String>,
    paths: Paths,
}

/// A `FilesystemLoader` service: its root and paths. Each environment a
/// thread builds gets a new [`FilesystemLoader`] with them, which finds
/// the files, and a [`CompiledLoader`] over the registered templates.
#[derive(Debug)]
pub struct FilesystemLoaderObject {
    state: Mutex<State>,
}

/// The string at `i`.
fn text(arguments: &[Value], i: usize) -> String {
    arguments
        .get(i)
        .and_then(Value::to_php_string)
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// A namespace argument (default: the main namespace).
fn namespace(arguments: &[Value], i: usize) -> String {
    match arguments.get(i) {
        None | Some(Value::Null) => MAIN_NAMESPACE.to_owned(),
        Some(_) => text(arguments, i),
    }
}

/// `string|array $paths`.
fn path_list(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(paths)) => paths
            .values()
            .filter_map(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned())
            .collect(),
        Some(Value::Null) | None => Vec::new(),
        Some(path) => path
            .to_php_string()
            .map_or_default(|s| vec![s.to_string_lossy().into_owned()]),
    }
}

impl FilesystemLoaderObject {
    /// `new FilesystemLoader($paths, $rootPath)`.
    ///
    /// # Errors
    ///
    /// A `LoaderError` when a path is not a directory.
    pub fn new(paths: Vec<String>, root: Option<String>) -> Result<Self, twig::Error> {
        let loader = FilesystemLoader::new(paths, root.as_deref())?;
        Ok(Self {
            state: Mutex::new(State {
                paths: snapshot(&loader),
                root,
            }),
        })
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        super::downcast(value)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A new [`FilesystemLoader`] with the service's root and paths.
    ///
    /// # Errors
    ///
    /// When a path is no longer a directory.
    pub fn filesystem_loader(&self) -> Result<FilesystemLoader, twig::Error> {
        let state = self.lock();
        build(&state)
    }

    /// The paths of each namespace (`getNamespaces()`, `getPaths()`).
    #[must_use]
    pub fn paths(&self) -> Paths {
        self.lock().paths.clone()
    }

    /// The compiled templates this loader gives: the registered string
    /// templates (`createTemplate()`), then the compiled template of each
    /// file the loader finds.
    ///
    /// # Errors
    ///
    /// When a path is no longer a directory.
    pub fn template_loader(&self) -> Result<Rc<dyn TemplateLoader>, twig::Error> {
        let entries = templates();
        let strings = entries
            .iter()
            .copied()
            .filter(|(name, ..)| name.starts_with(b"__string_template__"))
            .collect();
        let files: Rc<dyn Loader> = Rc::new(self.filesystem_loader()?);
        Ok(Rc::new(ServiceTemplates {
            strings,
            files: CompiledLoader::new(files, entries),
        }))
    }

    /// Runs `change` on a loader with the current paths, and keeps its
    /// paths when it succeeds.
    fn change(
        &self,
        change: impl FnOnce(&FilesystemLoader) -> Result<(), twig::Error>,
    ) -> Result<(), twig::Error> {
        let mut state = self.lock();
        let loader = build(&state)?;
        change(&loader)?;
        state.paths = snapshot(&loader);
        Ok(())
    }
}

fn build(state: &State) -> Result<FilesystemLoader, twig::Error> {
    let loader = FilesystemLoader::new(Vec::<String>::new(), state.root.as_deref())?;
    for (namespace, paths) in &state.paths {
        loader.set_paths(paths.iter().cloned(), namespace)?;
    }
    Ok(loader)
}

fn snapshot(loader: &FilesystemLoader) -> Paths {
    loader
        .namespaces()
        .into_iter()
        .map(|namespace| {
            let paths = loader.paths(&namespace);
            (namespace, paths)
        })
        .collect()
}

/// The compiled templates of an environment built from the container.
struct ServiceTemplates {
    strings: Vec<CompiledEntry>,
    files: CompiledLoader,
}

impl ServiceTemplates {
    fn string(&self, name: &[u8], index: Option<i64>) -> Option<&CompiledEntry> {
        self.strings
            .iter()
            .find(|(n, i, ..)| *n == name && *i == index)
    }
}

impl TemplateLoader for ServiceTemplates {
    fn compiled(
        &self,
        name: &[u8],
        index: Option<i64>,
    ) -> Result<&'static dyn CompiledTemplate, twig::Error> {
        match self.string(name, index) {
            Some((_, _, template, _)) => Ok(*template),
            None => self.files.compiled(name, index),
        }
    }

    fn exists(&self, name: &[u8]) -> bool {
        self.string(name, None).is_some() || self.files.exists(name)
    }

    fn source_context(&self, name: &[u8]) -> Result<Source, twig::Error> {
        match self.string(name, None) {
            Some((name, _, _, code)) => Ok(Source::new(
                code.to_vec(),
                String::from_utf8_lossy(name).into_owned(),
            )),
            None => self.files.source_context(name),
        }
    }
}

impl PhpObject for FilesystemLoaderObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS)
            || class.eq_ignore_ascii_case("Twig\\Loader\\LoaderInterface")
    }

    fn methods(&self) -> Vec<String> {
        [
            "getPaths",
            "getNamespaces",
            "setPaths",
            "addPath",
            "prependPath",
            "exists",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let result = match name.to_ascii_lowercase().as_str() {
            "getpaths" => {
                let namespace = namespace(arguments, 0);
                let paths = self
                    .paths()
                    .into_iter()
                    .find(|(n, _)| *n == namespace)
                    .map_or_default(|(_, paths)| paths);
                Ok(Value::Array(PhpArray::list(
                    paths.into_iter().map(Value::from),
                )))
            }
            "getnamespaces" => Ok(Value::Array(PhpArray::list(
                self.paths().into_iter().map(|(n, _)| Value::from(n)),
            ))),
            "setpaths" => {
                let paths = path_list(arguments.first());
                let namespace = namespace(arguments, 1);
                self.change(|loader| loader.set_paths(paths, &namespace))
                    .map(|()| Value::Null)
            }
            "addpath" => {
                let path = text(arguments, 0);
                let namespace = namespace(arguments, 1);
                self.change(|loader| loader.add_path(&path, &namespace))
                    .map(|()| Value::Null)
            }
            "prependpath" => {
                let path = text(arguments, 0);
                let namespace = namespace(arguments, 1);
                self.change(|loader| loader.prepend_path(&path, &namespace))
                    .map(|()| Value::Null)
            }
            "exists" => {
                let name = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .unwrap_or_default();
                self.filesystem_loader()
                    .map(|loader| Value::Bool(Loader::exists(&loader, name.as_bytes())))
            }
            _ => return None,
        };
        Some(result.map_err(|e| super::thrown(&e)))
    }
}

/// The constructor arguments of a `FilesystemLoader` service:
/// `$paths` (0) and `$rootPath` (1), by position or by name.
///
/// # Errors
///
/// A `LoaderError` when a path is not a directory.
pub fn construct(arguments: &PhpArray) -> Result<Value, Thrown> {
    let argument = |i: i64, name: &str| {
        arguments
            .get(&Key::Int(i))
            .or_else(|| arguments.get(&Key::from(name)))
    };
    let paths = path_list(argument(0, "paths"));
    let root = argument(1, "rootPath")
        .filter(|root| !root.is_null())
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned());
    FilesystemLoaderObject::new(paths, root)
        .map(|loader| Value::Object(Arc::new(loader)))
        .map_err(|e| super::thrown(&e))
}
